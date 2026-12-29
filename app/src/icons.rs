use gtk::cairo::{Context, LineCap, LineJoin};
use gtk::prelude::*;
use gtk::{Align, DrawingArea};
use std::cell::Cell;
use std::f64::consts::PI;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum IconState {
    Idle,
    Active,
    Bypass,
}

#[derive(Clone)]
pub struct ProfileIcon {
    pub widget: DrawingArea,
    state: Rc<Cell<IconState>>,
}

impl ProfileIcon {
    pub fn new(profile_key: &'static str) -> Self {
        let area = DrawingArea::new();
        area.set_size_request(22, 22);
        area.set_halign(Align::Center);
        area.set_valign(Align::Center);

        let state = Rc::new(Cell::new(IconState::Idle));
        let state_draw = Rc::clone(&state);

        area.connect_draw(move |_w, cr| {
            draw_icon(cr, profile_key, state_draw.get());
            gtk::glib::Propagation::Proceed
        });

        Self { widget: area, state }
    }

    pub fn set_state(&self, next: IconState) {
        if self.state.get() != next {
            self.state.set(next);
            self.widget.queue_draw();
        }
    }
}

fn draw_icon(cr: &Context, key: &str, state: IconState) {
    let _ = cr.save();
    cr.scale(22.0 / 24.0, 22.0 / 24.0);

    match state {
        IconState::Active => cr.set_source_rgb(0.38, 0.71, 1.0),
        IconState::Bypass => cr.set_source_rgb(0.98, 0.75, 0.14),
        IconState::Idle => cr.set_source_rgb(0.58, 0.64, 0.72),
    }

    cr.set_line_width(1.9);
    cr.set_line_cap(LineCap::Round);
    cr.set_line_join(LineJoin::Round);

    match key {
        "maxxsense" => {
            let pts = [
                (2.0, 13.0),
                (5.5, 13.0),
                (8.0, 5.0),
                (11.5, 19.0),
                (15.0, 7.5),
                (18.0, 13.0),
                (22.0, 13.0),
            ];
            cr.move_to(pts[0].0, pts[0].1);
            for (x, y) in &pts[1..] {
                cr.line_to(*x, *y);
            }
            let _ = cr.stroke();
        }
        "music" => {
            cr.move_to(9.0, 17.0);
            cr.line_to(9.0, 6.0);
            cr.line_to(19.0, 4.0);
            cr.line_to(19.0, 15.0);
            let _ = cr.stroke();
            cr.arc(6.8, 17.5, 2.3, 0.0, 2.0 * PI);
            let _ = cr.fill();
            cr.arc(16.8, 15.5, 2.3, 0.0, 2.0 * PI);
            let _ = cr.fill();
        }
        "movies" => {
            cr.rectangle(3.0, 4.5, 18.0, 12.5);
            let _ = cr.stroke();
            cr.move_to(8.0, 20.0);
            cr.line_to(16.0, 20.0);
            let _ = cr.stroke();
            cr.move_to(10.5, 8.2);
            cr.line_to(15.2, 10.75);
            cr.line_to(10.5, 13.3);
            cr.close_path();
            let _ = cr.fill();
        }
        "voice" => {
            cr.arc(12.0, 7.5, 3.0, PI, 0.0);
            cr.line_to(15.0, 12.0);
            cr.arc(12.0, 12.0, 3.0, 0.0, PI);
            cr.close_path();
            let _ = cr.stroke();
            cr.arc(12.0, 12.0, 5.8, 0.1 * PI, 0.9 * PI);
            let _ = cr.stroke();
            cr.move_to(12.0, 17.8);
            cr.line_to(12.0, 21.0);
            cr.move_to(8.5, 21.0);
            cr.line_to(15.5, 21.0);
            let _ = cr.stroke();
        }
        "gaming" => {
            cr.move_to(5.5, 7.5);
            cr.line_to(18.5, 7.5);
            cr.curve_to(21.5, 7.5, 22.0, 14.5, 20.0, 17.5);
            cr.curve_to(18.5, 19.5, 16.5, 16.5, 15.0, 15.5);
            cr.line_to(9.0, 15.5);
            cr.curve_to(7.5, 16.5, 5.5, 19.5, 4.0, 17.5);
            cr.curve_to(2.0, 14.5, 2.5, 7.5, 5.5, 7.5);
            let _ = cr.stroke();
            cr.move_to(6.2, 11.5);
            cr.line_to(9.8, 11.5);
            cr.move_to(8.0, 9.7);
            cr.line_to(8.0, 13.3);
            let _ = cr.stroke();
            cr.arc(15.6, 10.6, 1.0, 0.0, 2.0 * PI);
            let _ = cr.fill();
            cr.arc(17.7, 12.4, 1.0, 0.0, 2.0 * PI);
            let _ = cr.fill();
        }
        _ => {
            cr.move_to(3.5, 9.5);
            cr.line_to(7.2, 9.5);
            cr.line_to(11.8, 5.5);
            cr.line_to(11.8, 18.5);
            cr.line_to(7.2, 14.5);
            cr.line_to(3.5, 14.5);
            cr.close_path();
            let _ = cr.stroke();
            cr.move_to(15.5, 9.0);
            cr.line_to(20.5, 15.0);
            cr.move_to(20.5, 9.0);
            cr.line_to(15.5, 15.0);
            let _ = cr.stroke();
        }
    }

    let _ = cr.restore();
}
