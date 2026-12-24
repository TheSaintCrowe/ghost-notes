use crate::store::Place;
use windows_sys::Win32::Foundation::RECT;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl From<RECT> for Area {
    fn from(r: RECT) -> Self {
        Area { x: r.left, y: r.top, w: r.right - r.left, h: r.bottom - r.top }
    }
}

pub fn place_of(app: Area, note: Area, scale: f64) -> Place {
    let left = note.x - app.x;
    let right = app.x + app.w - (note.x + note.w);
    let top = note.y - app.y;
    let bottom = app.y + app.h - (note.y + note.h);
    Place {
        right: right < left,
        bottom: bottom < top,
        dx: left.min(right) as f64 / scale,
        dy: top.min(bottom) as f64 / scale,
    }
}

pub fn area_of(place: Place, size: (f64, f64), app: Area, screen: Area, scale: f64) -> Area {
    let px = |v: f64| (v * scale).round() as i32;
    let (w, h) = (px(size.0).min(screen.w), px(size.1).min(screen.h));
    let x = if place.right { app.x + app.w - w - px(place.dx) } else { app.x + px(place.dx) };
    let y = if place.bottom { app.y + app.h - h - px(place.dy) } else { app.y + px(place.dy) };
    Area {
        x: x.clamp(screen.x, screen.x + screen.w - w),
        y: y.clamp(screen.y, screen.y + screen.h - h),
        w,
        h,
    }
}

pub fn first_place(number: usize) -> Place {
    let step = (number % 8) as f64 * 28.0;
    Place { right: true, bottom: false, dx: 20.0 + step, dy: 56.0 + step }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Area = Area { x: 0, y: 0, w: 1920, h: 1080 };

    #[test]
    fn a_note_keeps_its_corner_when_the_app_is_resized() {
        let app = Area { x: 100, y: 100, w: 1000, h: 700 };
        let note = Area { x: 830, y: 150, w: 250, h: 190 };
        let place = place_of(app, note, 1.0);
        assert!(place.right && !place.bottom);
        assert_eq!(area_of(place, (250.0, 190.0), app, SCREEN, 1.0), note);
        let bigger = Area { w: 1200, ..app };
        assert_eq!(area_of(place, (250.0, 190.0), bigger, SCREEN, 1.0).x, note.x + 200);
        let moved = Area { x: 0, y: 0, ..app };
        assert_eq!(area_of(place, (250.0, 190.0), moved, SCREEN, 1.0), Area { x: 730, y: 50, ..note });
    }

    #[test]
    fn a_note_never_leaves_the_screen() {
        let app = Area { x: 1800, y: -200, w: 1000, h: 700 };
        for n in 0..20 {
            let a = area_of(first_place(n), (250.0, 190.0), app, SCREEN, 1.5);
            assert!(a.x >= 0 && a.y >= 0 && a.x + a.w <= 1920 && a.y + a.h <= 1080, "{a:?}");
        }
        let left = Area { x: -1900, y: 0, w: 800, h: 600 };
        let second = Area { x: -1920, y: 0, w: 1920, h: 1080 };
        assert!(area_of(first_place(0), (250.0, 190.0), left, second, 1.0).x < 0);
        assert_eq!(area_of(first_place(0), (9000.0, 9000.0), app, SCREEN, 1.0), SCREEN);
    }

    #[test]
    fn places_survive_another_scale() {
        let app = Area { x: 0, y: 0, w: 1000, h: 800 };
        let place = place_of(app, Area { x: 30, y: 45, w: 300, h: 150 }, 1.5);
        assert_eq!((place.dx, place.dy), (20.0, 30.0));
        assert_eq!(area_of(place, (200.0, 100.0), app, SCREEN, 1.0), Area { x: 20, y: 30, w: 200, h: 100 });
    }
}
