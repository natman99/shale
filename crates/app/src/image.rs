//! Embedding images in a note: resolving an embed target to a file in the vault
//! and sizing the picture for the room the editor has.
//!
//! The buffer keeps the source line (`![[diagram.png|300]]`) exactly as the file
//! holds it, so the picture is only a paint decision — the same rule live
//! preview follows for every other piece of markdown syntax. A row the cursor is
//! on is drawn as its source so it stays editable, and a row that is nothing but
//! an embed is drawn as the image.

use std::path::PathBuf;
use std::sync::Arc;

use gpui::{Pixels, RenderImage, px};
use shale_core::Vault;
use shale_core::vault::{LinkResolver, VaultEntry};

/// The tallest an embedded image may be drawn, however tall the file is. A
/// screenshot taller than the window would push the rest of the note off screen.
pub(crate) const MAX_HEIGHT: f32 = 600.;

/// An image row's paint plan: which file to draw and what size the note asked
/// for. Resolved once per frame per row, before the picture itself is loaded.
#[derive(Clone, Debug)]
pub(crate) struct ImagePlan {
    /// Absolute path of the attachment file.
    pub(crate) path: PathBuf,
    /// A width in pixels from the embed's size suffix, if it had one.
    pub(crate) width: Option<f32>,
    /// A height in pixels, from the `WxH` forms only.
    pub(crate) height: Option<f32>,
}

/// An embedded image as it is painted: the decoded file and the rectangle it
/// fits in, which is also the height of the display line that carries it.
#[derive(Clone)]
pub(crate) struct ImagePaint {
    /// The decoded image, ready for gpui's painter.
    pub(crate) image: Arc<RenderImage>,
    /// Width in pixels.
    pub(crate) width: Pixels,
    /// Height in pixels.
    pub(crate) height: Pixels,
}

/// The pictures one buffer row holds, and where they sit.
///
/// `whole` is the row that is nothing but an embed: the editor hands the entire
/// display line over to that picture. `inline` are the embeds sitting inside a
/// row's text — the form a picture imported from another editor arrives in — each
/// with the buffer bytes its source occupies, which is what the paint hides and
/// the room replaces.
#[derive(Clone, Debug, Default)]
pub(crate) struct RowImages {
    /// The picture the whole row is drawn as, when the row is nothing but an embed.
    pub(crate) whole: Option<ImagePlan>,
    /// Each embed inside the row's text, in the order they sit, with the buffer
    /// bytes of its source.
    pub(crate) inline: Vec<(std::ops::Range<usize>, ImagePlan)>,
}

/// Every picture in the note, indexed by row: the whole-row case and the inline
/// case, resolved against the vault's attachment list in one pass.
pub(crate) fn images_by_row(
    text: &str,
    vault: &Vault,
    attachments: &[VaultEntry],
) -> Vec<RowImages> {
    // One table build for the whole note. `Vault::resolve_attachment` is the
    // single-link convenience, and it builds the lookup tables on every call;
    // this runs on every editor render, so paying per embed line would be
    // paying per line times the whole attachment list.
    let resolver = LinkResolver::new(attachments);
    let mut at = 0usize;
    text.split('\n')
        .map(|line| {
            let start = at;
            at += line.len() + 1;
            let mut row = RowImages::default();
            if let Some(embed) = shale_core::markdown::line_image_embed(line) {
                row.whole = resolver
                    .resolve_attachment(&embed.target)
                    .map(|entry| ImagePlan {
                        path: vault.root().join(&entry.path),
                        width: embed.width,
                        height: embed.height,
                    });
                return row;
            }
            for (range, embed) in shale_core::markdown::image_embeds_in_line(line) {
                let Some(entry) = resolver.resolve_attachment(&embed.target) else {
                    continue;
                };
                row.inline.push((
                    (start + range.start)..(start + range.end),
                    ImagePlan {
                        path: vault.root().join(&entry.path),
                        width: embed.width,
                        height: embed.height,
                    },
                ));
            }
            row
        })
        .collect()
}

/// The size to draw an image at: the one the note asked for, or the file's own,
/// scaled down to fit `available` pixels of width and [`MAX_HEIGHT`] of height.
/// An image is never enlarged, because a 4000-pixel screenshot would otherwise
/// fill the window on its own.
pub(crate) fn fit_size(
    natural_w: f32,
    natural_h: f32,
    plan: &ImagePlan,
    available: f32,
) -> (f32, f32) {
    // One dimension asked for means the other follows the file's ratio; both
    // means the note knows best.
    let (w, h) = match (plan.width, plan.height) {
        (Some(w), Some(h)) => (w, h),
        (Some(w), None) if natural_w > 0. => (w, natural_h * (w / natural_w)),
        (None, Some(h)) if natural_h > 0. => (natural_w * (h / natural_h), h),
        _ => (natural_w, natural_h),
    };
    if w <= 0. || h <= 0. {
        return (0., 0.);
    }
    // A frame that has not been laid out yet has no width to fit into, so the
    // picture is drawn at its own size until the next one.
    let fit = if available > 0. {
        (available / w).min(1.)
    } else {
        1.
    }
    .min((MAX_HEIGHT / h).min(1.));
    (w * fit, h * fit)
}

/// [`fit_size`] for a decoded file: its pixel size divided by the window's scale
/// factor, which is what turns the file's own pixels into the pixels we draw it
/// with.
pub(crate) fn draw_size(
    image: &Arc<RenderImage>,
    scale: f32,
    available: Pixels,
    plan: &ImagePlan,
) -> ImagePaint {
    let size = image.size(0);
    let scale = scale.max(f32::EPSILON);
    let (w, h) = fit_size(
        size.width.0 as f32 / scale,
        size.height.0 as f32 / scale,
        plan,
        f32::from(available),
    );
    ImagePaint {
        image: Arc::clone(image),
        width: px(w),
        height: px(h),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plan with only the size suffix filled in, which is all the sizing cares
    /// about.
    fn plan(width: Option<f32>, height: Option<f32>) -> ImagePlan {
        ImagePlan {
            path: PathBuf::from("diagram.png"),
            width,
            height,
        }
    }

    #[test]
    fn an_image_fits_the_editor_without_growing() {
        // A wide screenshot is scaled down to the room there is, ratio kept.
        assert_eq!(
            fit_size(2000., 1000., &plan(None, None), 800.),
            (800., 400.)
        );
        // A small one is drawn at its own size: upscaling would only blur it.
        assert_eq!(fit_size(100., 80., &plan(None, None), 800.), (100., 80.));
        // A very tall one is capped by height instead of by width.
        let (w, h) = fit_size(400., 4000., &plan(None, None), 2000.);
        assert!(
            (w - 60.).abs() < 0.01 && (h - MAX_HEIGHT).abs() < 0.01,
            "width follows the height cap: {w} x {h}"
        );
        // Before the first layout there is no width to fit into, so only the
        // height cap applies.
        assert_eq!(fit_size(2000., 1000., &plan(None, None), 0.), (1200., 600.));
        // A file that reports no size draws nothing rather than dividing by zero.
        assert_eq!(fit_size(0., 0., &plan(None, None), 800.), (0., 0.));
    }

    #[test]
    fn a_size_suffix_sets_the_box_and_keeps_the_ratio() {
        assert_eq!(
            fit_size(640., 480., &plan(Some(320.), None), 2000.),
            (320., 240.)
        );
        assert_eq!(
            fit_size(640., 480., &plan(Some(100.), Some(50.)), 2000.),
            (100., 50.)
        );
        // The note may ask for more room than there is; the room still wins.
        assert_eq!(
            fit_size(640., 480., &plan(Some(1600.), None), 800.),
            (800., 600.)
        );
    }

    /// A picture that arrives in the form another editor writes — an embed in the
    /// middle of a sentence — is found with the bytes its source occupies, which is
    /// what the paint hides and the room replaces.
    #[test]
    fn an_embed_inside_a_sentence_is_found_with_its_bytes() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        std::fs::create_dir_all(dir.path().join("attachments"))?;
        std::fs::write(dir.path().join("attachments/map.png"), "not really a png")?;
        let vault = Vault::open(dir.path())?;
        let attachments = vault.list_attachments()?;

        let text = "the keep, seen from the wall: ![[map.png]] and back again\n";
        let rows = images_by_row(text, &vault, &attachments);
        assert!(
            rows[0].whole.is_none(),
            "the row is not nothing but a picture"
        );
        assert_eq!(rows[0].inline.len(), 1, "one picture inside the text");
        let (range, plan) = &rows[0].inline[0];
        assert_eq!(&text[range.clone()], "![[map.png]]");
        assert_eq!(plan.path, vault.root().join("attachments/map.png"));
        // The bytes are buffer offsets, not line offsets: the second row's embed
        // counts the first row's length.
        let text = "one\ntwo ![[map.png]]\n";
        let rows = images_by_row(text, &vault, &attachments);
        let (range, _) = &rows[1].inline[0];
        assert_eq!(&text[range.clone()], "![[map.png]]");
        // The form capture writes is a vault-relative path rather than a bare
        // name: the same file, named the way the note knows it.
        let text = "x ![[attachments/map.png]] y";
        let rows = images_by_row(text, &vault, &attachments);
        assert_eq!(rows[0].inline.len(), 1, "a path-form embed resolves too");
        Ok(())
    }

    #[test]
    fn an_embed_resolves_to_a_file_in_the_vault() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        std::fs::create_dir_all(dir.path().join("assets"))?;
        std::fs::write(dir.path().join("assets/Diagram.png"), "not really a png")?;
        let vault = Vault::open(dir.path())?;
        let attachments = vault.list_attachments()?;

        let text = "intro\n![[diagram.png]]\n![[missing.png]]\ntext ![[diagram.png]]\n";
        let rows = images_by_row(text, &vault, &attachments);
        assert_eq!(rows.len(), 5, "one entry per buffer row");
        assert!(
            rows[0].whole.is_none() && rows[0].inline.is_empty(),
            "ordinary text"
        );
        assert_eq!(
            rows[1].whole.as_ref().unwrap().path,
            vault.root().join("assets/Diagram.png"),
            "a bare file name resolves anywhere in the vault"
        );
        assert!(
            rows[2].whole.is_none() && rows[2].inline.is_empty(),
            "an embed that names no file stays text"
        );
        assert!(
            rows[3].whole.is_none(),
            "a row with other text on it is not drawn as a whole picture"
        );
        assert_eq!(
            rows[3].inline.len(),
            1,
            "...and its embed is drawn inside the row's text instead"
        );
        Ok(())
    }
}
