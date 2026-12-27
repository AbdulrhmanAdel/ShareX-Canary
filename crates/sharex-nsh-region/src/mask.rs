//! Cuts a captured image to the shape of an ellipse or freehand region.

use image::{Rgba, RgbaImage};
use tiny_skia::{FillRule, Mask, PathBuilder, Rect, Transform};

use crate::selection::{CaptureRegion, RegionShape};

/// Makes everything outside `region` transparent, with antialiased edges, as C# ShareX does. `region` is in the
/// pixels of `image`. A rectangle leaves the image as it is.
pub fn mask_region(image: &mut RgbaImage, region: &CaptureRegion) {
    let path = match region.shape {
        RegionShape::Rectangle => None,
        RegionShape::Ellipse => {
            let b = region.bounds;
            Rect::from_xywh(b.x as f32, b.y as f32, b.width as f32, b.height as f32).and_then(PathBuilder::from_oval)
        }
        RegionShape::Freehand => {
            let mut builder = PathBuilder::new();
            for (i, &(x, y)) in region.points.iter().enumerate() {
                if i == 0 {
                    builder.move_to(x as f32, y as f32);
                } else {
                    builder.line_to(x as f32, y as f32);
                }
            }
            builder.close();
            builder.finish()
        }
    };
    let (Some(path), Some(mut mask)) = (path, Mask::new(image.width(), image.height())) else {
        return;
    };
    mask.fill_path(&path, FillRule::EvenOdd, true, Transform::identity());
    for (pixel, &cover) in image.pixels_mut().zip(mask.data()) {
        if cover == 0 {
            *pixel = Rgba([0; 4]);
        } else if cover < 255 {
            pixel.0[3] = ((u16::from(pixel.0[3]) * u16::from(cover) + 127) / 255) as u8;
        }
    }
}
