//! Command implementations for the raytracer plugin.
//!
//! Provides the `ray` command (perform raytracing).

use patinae_plugin::prelude::*;

use crate::scene::raytrace_scene;
use crate::settings::read_ray_settings;

// ---------------------------------------------------------------------------
// RayCommand
// ---------------------------------------------------------------------------

pub(crate) struct RayCommand;

impl Command for RayCommand {
    fn name(&self) -> &str {
        "ray"
    }

    fn runtime_requirements(&self) -> CommandRuntimeRequirements {
        CommandRuntimeRequirements::GPU_COMMANDS
            .union(CommandRuntimeRequirements::RENDER_ARTIFACTS)
            .union(CommandRuntimeRequirements::GPU_PNG_EXPORT)
    }

    command_help! {
        CMD "ray"
        DESCRIPTION [
            "performs ray-tracing and saves the resulting image to a file.",
            "Ray tracing produces high-quality images with proper shadows, lighting,",
            "and transparency effects.",
        ]
        REQUIRED []
        OPTIONAL [
            { "width", "integer", "width in pixels", "current viewport width" },
            { "height", "integer", "height in pixels", "current viewport height" },
            { "antialias", "integer", "antialiasing level 1-4", "antialias setting" } => [
                "1 = no antialiasing",
                "2 = 2x2 supersampling",
                "3 = 3x3 supersampling",
                "4 = 4x4 supersampling",
            ],
            { "filename", "string", "output file path", "none (returns to display)" },
            { "quiet", "0/1", "suppress feedback", "0" },
        ]
        EXAMPLES [
            "ray                          # Raytrace at current resolution",
            "ray 1920, 1080               # Raytrace at 1080p",
            "ray 1920, 1080, 2            # Raytrace at 1080p with 2x2 AA",
            "ray width=1920, height=1080, filename=output.png",
        ]
        SEE ALSO [
            "png",
        ]
    }

    fn execute<'v, 'r>(
        &self,
        ctx: &mut CommandContext<'v, 'r, dyn ViewerLike + 'v>,
        args: &ParsedCommand,
    ) -> CmdResult {
        use std::time::Instant;

        let (width, height) = ray_dimensions(ctx.viewer.viewport_size(), args)?;

        let antialias =
            args.get_int(2)
                .or_else(|| args.get_named_int("antialias"))
                .unwrap_or_else(|| ctx.viewer.settings().ui.antialias as i64) as u32;

        let filename = args.get_str(3).or_else(|| args.get_named_str("filename"));
        let export = filename.map(|name| {
            let mut path = expand_path(name);
            if !path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
            {
                path.set_extension("png");
            }
            path
        });

        let quiet = args
            .get_bool(4)
            .or_else(|| args.get_named_bool("quiet"))
            .unwrap_or(false);

        let ray_settings = read_ray_settings(
            |name, default| ctx.setting_bool(name, default),
            |name, default| ctx.setting_int(name, default),
            |name, default| ctx.setting_float(name, default),
            ctx.setting_value("ray_trace_color")
                .and_then(|v| v.as_color())
                .unwrap_or_default(),
        );

        let start = Instant::now();

        let profile = raytrace_scene(
            ctx.viewer,
            &ray_settings,
            width,
            height,
            antialias,
            export.as_deref(),
        )
        .map_err(|e| CmdError::execution(format!("Ray tracing failed: {e}")))?;
        if export.is_none() {
            ctx.viewer.request_redraw();
        }
        if !quiet {
            for line in profile {
                ctx.print(&line);
            }
            let elapsed = start.elapsed();
            ctx.print(&format!(
                " Ray: render time {:02}:{:02}:{:02}.{:02}  ({}x{})",
                elapsed.as_secs() / 3600,
                (elapsed.as_secs() % 3600) / 60,
                elapsed.as_secs() % 60,
                elapsed.subsec_millis() / 10,
                width,
                height
            ));
            if let Some(path) = export {
                ctx.print(&format!(" Saved \"{}\"", path.display()));
            } else {
                ctx.print(
                    " Ray trace complete. Use 'png filename' to save, or interact to dismiss.",
                );
            }
        }
        Ok(())
    }
}

fn ray_dimensions(viewport: (u32, u32), args: &ParsedCommand) -> CmdResult<(u32, u32)> {
    let width = args.pixel_dimension(0, "width")?;
    let height = args.pixel_dimension(1, "height")?;
    patinae_scene::resolve_pixel_dimensions(viewport, width, height)
        .map_err(|error| CmdError::invalid_argument("dimensions", error))
}

#[test]
fn ray_dimensions_follow_the_viewport_and_validate_requested_axes() {
    let viewport = (320, 180);
    let ray = ParsedCommand::new("ray");
    for (args, expected) in [
        (ray.clone(), viewport),
        (ray.clone().with_arg(160), (160, 90)),
        (ray.clone().with_named_arg("height", 72), (128, 72)),
        (ray.clone().with_arg(71).with_arg(57), (71, 57)),
    ] {
        assert_eq!(ray_dimensions(viewport, &args).unwrap(), expected);
    }
    let mut viewer = patinae_scene::SessionAdapter {
        session: &mut patinae_scene::Session::new(),
        render_context: None,
        default_size: viewport,
        needs_redraw: &mut false,
    };
    let mut ctx = CommandContext::new(&mut viewer as &mut dyn ViewerLike);
    for (args, reason) in [
        (ray.clone().with_arg(-1), "positive integer"),
        (ray.clone().with_named_arg("height", 0), "positive integer"),
        (ray.clone().with_arg(2.5), "positive integer"),
        (
            ray.clone().with_arg(i64::from(u32::MAX) + 1),
            "positive integer",
        ),
        (
            ray.clone().with_named_arg("height", i64::from(u32::MAX)),
            "pixel range",
        ),
        (
            ray.with_arg(i64::from(u32::MAX)).with_arg(1).with_arg(4),
            "width overflow",
        ),
    ] {
        let error = RayCommand.execute(&mut ctx, &args).unwrap_err().to_string();
        assert!(error.contains(reason), "{args:?}: {error}");
    }
}

// ---------------------------------------------------------------------------
// Helper: expand ~ in paths
// ---------------------------------------------------------------------------

fn expand_path(path: &str) -> std::path::PathBuf {
    if path.starts_with('~') {
        if let Some(home) = dirs_hint() {
            return std::path::PathBuf::from(path.replacen('~', &home, 1));
        }
    }
    std::path::PathBuf::from(path)
}

fn dirs_hint() -> Option<String> {
    std::env::var("HOME").ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ray_command_requests_native_gpu_artifacts() {
        let requirements = RayCommand.runtime_requirements();

        assert!(requirements.contains(CommandRuntimeRequirements::GPU_COMMANDS));
        assert!(requirements.contains(CommandRuntimeRequirements::GPU_PNG_EXPORT));
        assert!(requirements.contains(CommandRuntimeRequirements::RENDER_ARTIFACTS));
        assert!(!requirements.contains(CommandRuntimeRequirements::TRACE_GEOMETRY_STREAM));
        assert!(!requirements.contains(CommandRuntimeRequirements::DISPLAYED_GEOMETRY));
        assert!(!requirements.contains(CommandRuntimeRequirements::FULL_SESSION));
    }
}
