use std::sync::mpsc::Sender;

use wayland_backend::client::ObjectId;

use crate::Window;
use crate::wm::HashMap;
use crate::wm::slide::Slide;
use crate::wm::task::Task;
use crate::wm::utils::{Dimension, Position};

#[derive(Debug)]
pub struct Workspace {
    pub id: String,
    pub coord: Position,
    // TODO: remove dimensions, workspace shouldn't have dimensions - need to have a "center"
    // position instead?
    pub dimensions: Dimension,
    pub slides: Vec<Slide>,
    pub active_slide: usize,
    pub child_rearrange_required: bool,
    pub focus_active_requested: bool,
    pub new_slide_id: u16,
    pub inner_gaps: i32,

    queue_tx: Sender<Task>,
}

impl Workspace {
    pub fn new(id: &str, queue_tx: Sender<Task>) -> Self {
        // TODO: update dimension on monitor focus
        let replace_this_dimension = Dimension {
            width: 1920,
            height: 1080,
        };
        Self {
            id: id.to_owned(),
            coord: Position { x: 0, y: 0 },
            dimensions: replace_this_dimension,
            slides: vec![Slide::new(0, replace_this_dimension, queue_tx.clone())],
            active_slide: 0,
            child_rearrange_required: true,
            focus_active_requested: false,
            new_slide_id: 0,
            inner_gaps: 10,
            queue_tx,
        }
    }

    pub fn new_slide_id(&mut self) -> u16 {
        self.new_slide_id += 1;
        self.new_slide_id
    }

    pub fn rearrange(&mut self) {
        let mut running_y = 0;

        for slide in self.slides.iter_mut() {
            slide.position = Position {
                x: self.coord.x,
                y: self.coord.y + running_y,
            };
            slide.rearrange();
            running_y += slide.dimensions.height + self.inner_gaps;
        }
    }

    pub fn active_slide_mut(&mut self) -> &mut Slide {
        if self.slides.is_empty() {
            let id = self.new_slide_id();
            self.slides
                .push(Slide::new(id, self.dimensions, self.queue_tx.clone()));
            self.rearrange();
        }
        self.slides.get_mut(self.active_slide).unwrap()
    }

    pub fn moveto_next_slide(&mut self, windows: &mut HashMap<ObjectId, Window>) {
        let active_slide = self
            .slides
            .get_mut(self.active_slide)
            .unwrap_or_else(|| panic!("can't find active slide!!"));

        if active_slide.windows.is_empty() {
            return;
        }

        let window_id = active_slide.windows.remove(active_slide.active_window);
        active_slide.rearrange();

        self.next_slide();
        let active_slide = self
            .slides
            .get_mut(self.active_slide)
            .unwrap_or_else(|| panic!("can't find the active slide"));
        if active_slide.active_window != 0 {
            active_slide.active_window -= 1;
        }
        active_slide.attach_window(window_id.clone());

        if let Some(window) = windows.get_mut(&window_id) {
            window.location.as_mut().unwrap().slide_id = active_slide.id;
        }
    }

    pub fn moveto_prev_slide(&mut self, windows: &mut HashMap<ObjectId, Window>) {
        let active_slide = self
            .slides
            .get_mut(self.active_slide)
            .unwrap_or_else(|| panic!("can't find active slide!!"));

        if active_slide.windows.is_empty() {
            return;
        }

        let window_id = active_slide.windows.remove(active_slide.active_window);
        active_slide.rearrange();

        self.prev_slide();
        let active_slide = self
            .slides
            .get_mut(self.active_slide)
            .unwrap_or_else(|| panic!("can't find the active slide"));
        if active_slide.active_window != 0 {
            active_slide.active_window -= 1;
        }
        active_slide.attach_window(window_id.clone());

        let window = windows.get_mut(&window_id).unwrap();
        window.location.as_mut().unwrap().slide_id = active_slide.id;
    }

    pub fn next_slide(&mut self) {
        if let Some(current_slide) = self.slides.get(self.active_slide) {
            let new_slide_index = self.active_slide + 1;

            if !current_slide.windows.is_empty() {
                if new_slide_index == self.slides.len() {
                    let id = self.new_slide_id();
                    self.slides
                        .push(Slide::new(id, self.dimensions, self.queue_tx.clone()));
                    self.rearrange();
                }
                self.active_slide += 1;
            } else if new_slide_index != self.slides.len() {
                self.slides.remove(self.active_slide);
                self.rearrange();
            }
        }
    }

    pub fn prev_slide(&mut self) {
        if self.active_slide == 0 {
            if let Some(first_slide) = self.slides.first() {
                if first_slide.windows.is_empty() {
                    return;
                } else {
                    let id = self.new_slide_id();
                    self.slides
                        .insert(0, Slide::new(id, self.dimensions, self.queue_tx.clone()));
                    self.active_slide = 0;
                }
            }
        } else {
            if let Some(original_slide) = self.slides.get(self.active_slide)
                && original_slide.windows.is_empty()
            {
                self.slides.remove(self.active_slide);
            }
            self.active_slide -= 1;
        }
        self.rearrange();
    }
}
