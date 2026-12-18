use std::sync::mpsc::Sender;
use std::time::Instant;

use crate::wm::task::Task;
use crate::wm::utils::Rect;
use crate::wm::utils::{Dimension, Position};
use serde::Deserialize;
use wayland_backend::client::ObjectId;

#[derive(Debug, Clone, Copy, Deserialize, Default, PartialEq)]
pub enum SlideType {
    #[default]
    Master,
    Floating,
    VerticalScroll,
}

#[derive(Debug)]
pub struct Slide {
    pub id: u16,
    pub slide_type: SlideType,
    pub position: Position,
    pub dimensions: Option<Dimension>,
    pub bounds: Option<Dimension>,
    pub windows: Vec<ObjectId>,
    pub active_window: usize,
    pub inner_gaps: i32,
    pub outer_gaps: i32,
    queue_tx: Sender<Task>,
}

impl Slide {
    pub fn new(id: u16, bounds: Option<Dimension>, queue_tx: Sender<Task>) -> Self {
        Self {
            id,
            slide_type: SlideType::VerticalScroll,
            position: Position { x: 0, y: 0 },
            dimensions: bounds,
            bounds,
            windows: Vec::new(),
            active_window: 0,
            inner_gaps: 10,
            outer_gaps: 20,
            queue_tx,
        }
    }

    pub fn attach_window(&mut self, window_id: ObjectId) {
        if self.windows.is_empty() {
            self.windows.insert(0, window_id);
        } else {
            self.active_window += 1;
            self.windows.insert(self.active_window, window_id);
        }
        self.rearrange();
    }

    // TODO: add config to loop?
    pub fn next_window(&mut self) {
        if self.active_window + 1 < self.windows.len() {
            self.active_window += 1;
        }
    }

    pub fn prev_window(&mut self) {
        if self.active_window > 0 {
            self.active_window -= 1;
        }
    }

    pub fn moveto_next_window(&mut self) {
        if self.active_window + 1 < self.windows.len() {
            let current_window = self.windows.remove(self.active_window);
            self.windows.insert(self.active_window + 1, current_window);
            self.active_window += 1;
            self.rearrange();
        }
    }

    pub fn moveto_prev_window(&mut self) {
        if self.active_window > 0 {
            let current_window = self.windows.remove(self.active_window);
            self.windows.insert(self.active_window - 1, current_window);
            self.active_window -= 1;
            self.rearrange();
        }
    }

    pub fn cycle_tiling(&mut self) {
        if self.slide_type == SlideType::VerticalScroll {
            self.outer_gaps = 0;
            self.inner_gaps = 0;
            self.slide_type = SlideType::Master;
            self.rearrange();
        } else if self.slide_type == SlideType::Master {
            self.outer_gaps = 20;
            self.inner_gaps = 10;
            self.slide_type = SlideType::VerticalScroll;
            self.rearrange();
        } else if self.slide_type == SlideType::Floating {
            self.outer_gaps = 0;
            self.inner_gaps = 0;
            self.slide_type = SlideType::VerticalScroll;
            self.rearrange();
        }
    }

    pub fn rearrange(&mut self) {
        if self.windows.is_empty() {
            return;
        }

        if self.active_window >= self.windows.len() {
            self.active_window = self.windows.len() - 1;
        }

        if let Some(Dimension { width, height }) = self.bounds {
            let bounds = Rect {
                x: self.position.x,
                y: self.position.y,
                width,
                height,
            };
            match self.slide_type {
                SlideType::Master => self.master_rearrange(bounds),
                SlideType::VerticalScroll => self.vertscroll_rearrange(bounds),
                _ => {}
            }
        }
    }

    fn vertscroll_rearrange(&mut self, bounds: Rect) {
        let window_width = bounds.width - 2 * self.outer_gaps;
        let window_height = bounds.height - 2 * self.outer_gaps;
        self.dimensions = Some(Dimension {
            height: window_height,
            width: bounds.width,
        });

        let active_index = self.active_window;

        let y = bounds.y - window_height / 2;

        let mut running_x = bounds.x - window_width / 2;
        for index in (0..active_index).rev() {
            running_x -= self.inner_gaps;
            running_x -= window_width;
            self.queue_tx
                .send(Task::SetWindowGeometry {
                    window_id: self.windows[index].clone(),
                    pos: Position { x: running_x, y },
                    dim: Dimension {
                        width: window_width,
                        height: window_height,
                    },
                    timer: Instant::now(),
                })
                .expect("couldn't send window geometry...");
        }

        let mut running_x = bounds.x - window_width / 2;
        for index in active_index..self.windows.len() {
            self.queue_tx
                .send(Task::SetWindowGeometry {
                    window_id: self.windows[index].clone(),
                    pos: Position { x: running_x, y },
                    dim: Dimension {
                        width: window_width,
                        height: window_height,
                    },
                    timer: Instant::now(),
                })
                .expect("couldn't send window geometry...");
            running_x += window_width;
            running_x += self.inner_gaps;
        }
    }

    fn master_rearrange(&mut self, bounds: Rect) {
        let slide_size = self.windows.len();
        self.dimensions = Some(Dimension {
            height: bounds.height,
            width: bounds.width,
        });

        let master_w = if slide_size > 1 {
            bounds.width / 2
        } else {
            bounds.width
        };

        for index in 0..self.windows.len() {
            if index == 0 {
                self.queue_tx
                    .send(Task::SetWindowGeometry {
                        window_id: self.windows[index].clone(),
                        pos: Position {
                            x: bounds.x - bounds.width / 2,
                            y: bounds.y - bounds.height / 2,
                        },
                        dim: Dimension {
                            width: master_w,
                            height: bounds.height,
                        },
                        timer: Instant::now(),
                    })
                    .expect("couldn't send window geometry...");
            } else {
                let stack_size = (slide_size - 1) as i32;
                let stack_h = bounds.height / stack_size;

                self.queue_tx
                    .send(Task::SetWindowGeometry {
                        window_id: self.windows[index].clone(),
                        pos: Position {
                            x: bounds.x,
                            y: bounds.y - bounds.height / 2 + ((index as i32 - 1) * stack_h),
                        },
                        dim: Dimension {
                            width: bounds.width - master_w,
                            height: stack_h,
                        },
                        timer: Instant::now(),
                    })
                    .expect("couldn't send window geometry...");
            }
        }
    }
}
