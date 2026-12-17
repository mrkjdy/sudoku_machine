use bevy::{
    asset::{io::Reader, AssetLoader, LoadContext, RenderAssetUsages},
    platform::collections::HashMap,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    ui::UiSystems,
};
use resvg::{tiny_skia, usvg};

use super::theme::node::ThemedIconColor;

#[derive(Component)]
#[require(ImageNode, ThemedIconColor, Pickable = Pickable::IGNORE)]
pub struct SvgIcon {
    pub source: &'static str,
    preload: Option<&'static str>,
}

impl SvgIcon {
    pub fn new(source: &'static str) -> Self {
        Self {
            source,
            preload: None,
        }
    }

    pub fn with_preload(mut self, source: &'static str) -> Self {
        self.preload = Some(source);
        self
    }
}

pub fn icon_label(label: &'static str) -> impl Bundle {
    // ThemedButton uses this child text as the button's accessible name.
    (
        Text::new(label),
        super::theme::text::ThemedFontWeight::Regular,
        Node {
            display: Display::None,
            ..default()
        },
    )
}

#[derive(Asset, TypePath)]
struct Svg {
    tree: usvg::Tree,
    images: HashMap<UVec2, Handle<Image>>,
}

#[derive(Default, TypePath)]
struct SvgLoader;

impl AssetLoader for SvgLoader {
    type Asset = Svg;
    type Settings = ();
    type Error = BevyError;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _: &Self::Settings,
        _: &mut LoadContext<'_>,
    ) -> Result<Svg, BevyError> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        Ok(Svg {
            tree: usvg::Tree::from_data(
                &bytes,
                &usvg::Options::default(),
                &usvg::Resolvers::default(),
            )?,
            images: HashMap::default(),
        })
    }

    fn extensions(&self) -> &[&str] {
        &["svg"]
    }
}

pub fn svg_plugin(app: &mut App) {
    app.init_asset::<Svg>()
        .init_asset_loader::<SvgLoader>()
        .add_systems(PostUpdate, update_icon_images.after(UiSystems::Layout));
}

fn update_icon_images(
    asset_server: Res<AssetServer>,
    mut svgs: ResMut<Assets<Svg>>,
    mut images: ResMut<Assets<Image>>,
    mut sources: Local<HashMap<&'static str, Handle<Svg>>>,
    mut icons: Query<(&SvgIcon, &ComputedNode, &mut ImageNode)>,
) {
    for (icon, node, mut image) in &mut icons {
        if node.is_empty() {
            continue;
        }
        let size = node.size().round().as_uvec2();
        if let Some(path) = icon.preload {
            sources
                .entry(path)
                .or_insert_with(|| asset_server.load(path));
        }
        let source = sources
            .entry(icon.source)
            .or_insert_with(|| asset_server.load(icon.source));
        let Some(svg) = svgs.get_mut_untracked(source.id()) else {
            continue;
        };
        let texture = svg
            .images
            .entry(size)
            .or_insert_with(|| images.add(rasterize(&svg.tree, size)));
        if image.image != *texture {
            image.image = texture.clone();
        }
    }
}

fn rasterize(tree: &usvg::Tree, size: UVec2) -> Image {
    let viewport = Vec2::new(tree.size().width(), tree.size().height());
    let size_px = size.as_vec2();
    let scale = (size_px / viewport).min_element();
    let offset = (size_px - viewport * scale) / 2.0;
    let transform = tiny_skia::Transform::from_row(scale, 0.0, 0.0, scale, offset.x, offset.y);
    let Some(mut pixmap) = tiny_skia::Pixmap::new(size.x, size.y) else {
        return Image::transparent();
    };
    resvg::render(tree, transform, &mut pixmap.as_mut());

    // Bevy UI samples straight-alpha RGBA textures.
    let pixels = pixmap
        .pixels()
        .iter()
        .flat_map(|pixel| {
            let color = pixel.demultiply();
            [color.red(), color.green(), color.blue(), color.alpha()]
        })
        .collect();
    Image::new(
        Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn ui_icons_rasterize_to_tintable_textures_at_each_scale() {
        let icons: [(&[u8], u32); 7] = [
            (include_bytes!("../../../assets/icons/back.svg"), 40),
            (include_bytes!("../../../assets/icons/backspace.svg"), 24),
            (include_bytes!("../../../assets/icons/pause.svg"), 40),
            (include_bytes!("../../../assets/icons/copy.svg"), 24),
            (include_bytes!("../../../assets/icons/info.svg"), 24),
            (include_bytes!("../../../assets/icons/check.svg"), 24),
            (include_bytes!("../../../assets/icons/chevron-down.svg"), 18),
        ];

        for (svg, edge) in icons {
            let tree =
                usvg::Tree::from_data(svg, &usvg::Options::default(), &usvg::Resolvers::default())
                    .unwrap();
            for scale in [1, 2] {
                let size = UVec2::splat(edge * scale);
                let image = rasterize(&tree, size);
                assert_eq!(image.size(), size);
                let data = image.data.unwrap();
                let (pixels, _) = data.as_chunks::<4>();
                assert_eq!(pixels[0], [0, 0, 0, 0]);
                assert!(pixels
                    .iter()
                    .any(|pixel| pixel[..3] == [255; 3] && pixel[3] >= 192));
                assert!(pixels
                    .iter()
                    .any(|pixel| (1..255).contains(&pixel[3]) && pixel[..3] == [255; 3]));
            }
        }
    }
}
