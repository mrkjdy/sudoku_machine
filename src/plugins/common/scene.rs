use bevy::{
    ecs::{
        error::Result as BevyResult,
        template::{Template, TemplateContext},
    },
    prelude::{Bundle, Scene},
    scene::{ResolveContext, ResolveSceneError, ResolvedScene},
};

/// Builds a fresh bundle on a scene entity, including any children the bundle spawns.
pub(in crate::plugins) struct BundleScene<F>(pub F);

impl<B: Bundle, F: Fn() -> B + Clone + Send + Sync + 'static> Scene for BundleScene<F> {
    fn resolve(
        self,
        _: &mut ResolveContext,
        scene: &mut ResolvedScene,
    ) -> Result<(), ResolveSceneError> {
        scene.push_bundle_template(self);
        Ok(())
    }
}

impl<B: Bundle, F: Fn() -> B + Clone> Template for BundleScene<F> {
    type Output = B;

    fn build_template(&self, _: &mut TemplateContext) -> BevyResult<B> {
        Ok((self.0)())
    }

    fn clone_template(&self) -> Self {
        Self(self.0.clone())
    }
}
