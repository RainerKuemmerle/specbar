//! Reads the properties of an item. Everything is untrusted: strings and images are bounded and a
//! property of the wrong type counts as absent.

use std::rc::Rc;

use zbus::wire::as_variant;
use zbus::wire::{DeserializeDict, OwnedObjectPath, Type};
use zbus::{Connection, Message};

use super::{Icon, Image, MAX_DESCRIPTION, MAX_TITLE, Props, Status, bounded};

const INTERFACE: &str = "org.kde.StatusNotifierItem";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
const MAX_NAME: usize = 4096;
const MAX_SIDE: i32 = 512;
/// Of one icon: how many sizes are kept, and their bytes together.
const MAX_IMAGES: usize = 8;
const MAX_IMAGE_BYTES: usize = 4 << 20;

/// Width, height and ARGB in network byte order.
type Pixmap = (i32, i32, Vec<u8>);
type ToolTip = (String, Vec<Pixmap>, String, String);

#[derive(Debug, Default, DeserializeDict, Type)]
#[zvariant(signature = "a{sv}", rename_all = "PascalCase")]
struct Raw {
    id: Option<String>,
    title: Option<String>,
    status: Option<String>,
    icon_name: Option<String>,
    icon_pixmap: Option<Vec<Pixmap>>,
    overlay_icon_name: Option<String>,
    overlay_icon_pixmap: Option<Vec<Pixmap>>,
    attention_icon_name: Option<String>,
    attention_icon_pixmap: Option<Vec<Pixmap>>,
    icon_theme_path: Option<String>,
    tool_tip: Option<ToolTip>,
    menu: Option<OwnedObjectPath>,
    item_is_menu: Option<bool>,
}

/// The usable images of a list, the largest sizes last.
fn images(mut pixmaps: Vec<Pixmap>) -> Vec<Rc<Image>> {
    pixmaps.retain(|(width, height, data)| {
        (1..=MAX_SIDE).contains(width)
            && (1..=MAX_SIDE).contains(height)
            && data.len() == *width as usize * *height as usize * 4
    });
    pixmaps.sort_by_key(|(width, height, _)| (*width).max(*height));
    let mut bytes = 0;
    pixmaps
        .into_iter()
        .take_while(|(_, _, data)| {
            bytes += data.len();
            bytes <= MAX_IMAGE_BYTES
        })
        .take(MAX_IMAGES)
        .map(|(width, height, mut data)| {
            for pixel in data.as_chunks_mut::<4>().0 {
                pixel.rotate_left(1);
            }
            Rc::new(Image {
                width: width as u32,
                height: height as u32,
                rgba: data,
            })
        })
        .collect()
}

fn name(value: Option<String>) -> String {
    value.filter(|v| v.len() <= MAX_NAME).unwrap_or_default()
}

impl Raw {
    fn bounded(self) -> Props {
        let text = |value: Option<String>, max| bounded(value.unwrap_or_default(), max);
        let icon = |icon_name, pixmaps: Option<Vec<Pixmap>>| Icon {
            name: name(icon_name),
            images: images(pixmaps.unwrap_or_default()),
        };
        let (_, _, tooltip_title, tooltip_description) = self.tool_tip.unwrap_or_default();
        Props {
            id: text(self.id, MAX_TITLE),
            title: text(self.title, MAX_TITLE),
            tooltip_title: bounded(tooltip_title, MAX_TITLE),
            tooltip_description: bounded(tooltip_description, MAX_DESCRIPTION),
            status: match self.status.as_deref() {
                Some("Passive") => Status::Passive,
                Some("NeedsAttention") => Status::NeedsAttention,
                _ => Status::Active,
            },
            icon: icon(self.icon_name, self.icon_pixmap),
            attention: icon(self.attention_icon_name, self.attention_icon_pixmap),
            overlay: icon(self.overlay_icon_name, self.overlay_icon_pixmap),
            theme_path: name(self.icon_theme_path),
            menu: self
                .menu
                .map(|path| path.as_str().to_owned())
                .filter(|p| p.len() <= MAX_NAME && p != "/" && p != "/NO_DBUSMENU")
                .unwrap_or_default(),
            item_is_menu: self.item_is_menu.unwrap_or_default(),
        }
    }
}

/// One property, or `None` if it is missing or not of its type.
async fn get<T>(connection: &Connection, to: &str, path: &str, property: &str) -> Option<T>
where
    T: for<'de> serde::Deserialize<'de> + Type,
{
    let body = (INTERFACE, property);
    let reply: Message = connection
        .call_method(Some(to), path, Some(PROPERTIES), "Get", &body)
        .await
        .ok()?;
    let body = reply.body();
    let value: as_variant::Deserialize<'_, T> = body.deserialize().ok()?;
    Some(value.0)
}

/// Why nothing could be read.
#[derive(Debug)]
pub(super) struct Unreadable;

/// All of them in one call, or one by one if that fails for a single odd one.
pub(super) async fn read(
    connection: &Connection,
    to: &str,
    path: &str,
) -> Result<Props, Unreadable> {
    let reply = connection
        .call_method(Some(to), path, Some(PROPERTIES), "GetAll", &INTERFACE)
        .await;
    match reply {
        Ok(reply) => {
            if let Ok(raw) = reply.body().deserialize::<Raw>() {
                return Ok(raw.bounded());
            }
        }
        // No answer in time: not another dozen calls.
        Err(zbus::Error::InputOutput(_)) => return Err(Unreadable),
        Err(_) => {}
    }
    macro_rules! get {
        ($property:literal) => {
            get(connection, to, path, $property).await
        };
    }
    let raw = Raw {
        id: get!("Id"),
        title: get!("Title"),
        status: get!("Status"),
        icon_name: get!("IconName"),
        icon_pixmap: get!("IconPixmap"),
        overlay_icon_name: get!("OverlayIconName"),
        overlay_icon_pixmap: get!("OverlayIconPixmap"),
        attention_icon_name: get!("AttentionIconName"),
        attention_icon_pixmap: get!("AttentionIconPixmap"),
        icon_theme_path: get!("IconThemePath"),
        tool_tip: get!("ToolTip"),
        menu: get!("Menu"),
        item_is_menu: get!("ItemIsMenu"),
    };
    // Not an item at all, or not yet.
    if raw.id.is_none() && raw.status.is_none() && raw.icon_name.is_none() {
        return Err(Unreadable);
    }
    Ok(raw.bounded())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_consistent_images_within_the_limits() {
        let pixmap = |w: i32, h: i32, len| (w, h, vec![9; len]);
        let kept = images(vec![
            pixmap(2, 2, 16),
            pixmap(0, 0, 0),
            pixmap(-1, -1, 4),
            pixmap(2, 2, 15),
            pixmap(513, 1, 513 * 4),
            pixmap(i32::MAX, i32::MAX, 4),
            pixmap(1, 1, 4),
        ]);
        let sizes: Vec<_> = kept.iter().map(|i| i.width).collect();
        assert_eq!(sizes, [1, 2]);
        // 1 MiB each
        let many = images(vec![pixmap(512, 512, 1 << 20); 20]);
        assert_eq!(many.len(), 4);
        assert_eq!(images(vec![pixmap(1, 1, 4); 20]).len(), MAX_IMAGES);
    }

    #[test]
    fn argb_becomes_rgba() {
        let image = &images(vec![(1, 1, vec![4, 1, 2, 3])])[0];
        assert_eq!(image.rgba, [1, 2, 3, 4]);
    }

    #[test]
    fn strings_are_bounded_and_odd_values_defaults() {
        let long = "é".repeat(100_000);
        let raw = Raw {
            title: Some(long.clone()),
            icon_name: Some(long.clone()),
            status: Some("Bogus".into()),
            tool_tip: Some((String::new(), Vec::new(), long.clone(), long)),
            ..Raw::default()
        };
        let props = raw.bounded();
        assert_eq!(props.title.chars().count(), MAX_TITLE);
        assert_eq!(props.icon.name, "");
        assert_eq!(props.status, Status::Active);
        assert_eq!(props.tooltip_title.chars().count(), MAX_TITLE);
        assert_eq!(props.tooltip_description.chars().count(), MAX_DESCRIPTION);
    }
}
