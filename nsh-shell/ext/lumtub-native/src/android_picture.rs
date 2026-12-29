//! The app's Java view that holds the picture's surface
//! (`android/java/.../PictureBox.java`), called from any thread.

use nsh_android::ComponentContext;
use nsh_android::jni::JNIEnv;
use nsh_android::jni::errors::Error;
use nsh_android::jni::objects::{GlobalRef, JValue};

use crate::android_java::class;

const CLASS: &str = "io.github.lumtub.nsh.PictureBox";

/// The view the picture shows in.
#[derive(Clone)]
pub(crate) struct PictureBox(pub(crate) GlobalRef);

impl PictureBox {
    /// A new one, and the view of the surface in it.
    pub(crate) fn new(
        env: &mut JNIEnv<'_>,
        context: &ComponentContext,
    ) -> Result<(PictureBox, GlobalRef), Error> {
        let class = class(env, CLASS)?;
        let view = env.new_object(
            &class,
            "(Landroid/content/Context;)V",
            &[JValue::Object(context.android_context().as_obj())],
        )?;
        let surface = env
            .call_method(&view, "surface", "()Landroid/view/SurfaceView;", &[])?
            .l()?;
        Ok((
            PictureBox(env.new_global_ref(view)?),
            env.new_global_ref(surface)?,
        ))
    }

    /// Gives the surface the picture's shape: its width over its height (0:
    /// the player's box), and whether it covers the box.
    pub(crate) fn shape(&self, aspect: f64, covers: bool) {
        let arguments = [JValue::Double(aspect), JValue::Bool(covers.into())];
        let shaped = nsh_android::with_env(|env| {
            env.call_method(self.0.as_obj(), "shape", "(DZ)V", &arguments)
                .map(|_| ())
        });
        if let Err(err) = shaped {
            crate::app_warn!("player: the picture keeps its box's shape: {err}");
        }
    }

    /// Whether the screen's hardware lays the warm light over a picture
    /// that MediaCodec decodes for it.
    pub(crate) fn warms(&self) -> bool {
        nsh_android::with_env(|env| env.call_method(self.0.as_obj(), "warms", "()Z", &[])?.z())
            .unwrap_or_else(|err| {
                crate::app_warn!("player: the screen's hardware is not known: {err}");
                false
            })
    }

    /// The surface of the layer that shows its picture times [lamp]
    /// (0xAARRGGBB), made the first time; none where there cannot be one.
    pub(crate) fn warm(&self, lamp: i32) -> Option<GlobalRef> {
        nsh_android::with_env(|env| {
            let surface = env
                .call_method(
                    self.0.as_obj(),
                    "warm",
                    "(I)Landroid/view/Surface;",
                    &[JValue::Int(lamp)],
                )?
                .l()?;
            if surface.is_null() {
                return Ok(None);
            }
            env.new_global_ref(surface).map(Some)
        })
        .unwrap_or_else(|err| {
            crate::app_warn!("player: no layer for the warm light: {err}");
            None
        })
    }

    /// Takes that layer away: nothing draws into it any more.
    pub(crate) fn unwarm(&self) {
        let gone = nsh_android::with_env(|env| {
            env.call_method(self.0.as_obj(), "unwarm", "()V", &[])
                .map(|_| ())
        });
        if let Err(err) = gone {
            crate::app_warn!("player: the warm light's layer stays: {err}");
        }
    }
}
