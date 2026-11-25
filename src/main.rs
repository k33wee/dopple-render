mod app;

use app::Applet;

fn main() -> cosmic::iced::Result {
    let default_level = std::env::var("LOG_LEVEL").unwrap_or_else(|_| "warn".to_string());
    let env = env_logger::Env::default()
        .filter_or("RUST_LOG", default_level)
        .write_style_or("LOG_STYLE", "always");
    env_logger::init_from_env(env);

    let mut standalone = std::env::var_os("COSMIC_PANEL_NAME").is_none();
    for argument in std::env::args().skip(1) {
        match argument.as_str() {
            "--standalone" => standalone = true,
            "--help" | "-h" => {
                println!(
                    "Dopple Render - screen mirroring for COSMIC\n\n\
                     Usage: dopple-render [--standalone]\n\n\
                     Add the applet in COSMIC Settings -> Desktop -> Panel -> Applets.\n\
                     Without a panel host, a regular window opens instead."
                );
                return Ok(());
            }
            _ => {
                eprintln!("Unknown option: {argument}. Use --help for usage.");
                std::process::exit(2);
            }
        }
    }
    if standalone {
        cosmic::app::run::<Applet>(
            cosmic::app::Settings::default()
                .size(app::WINDOW_SIZE)
                .exit_on_close(true),
            true,
        )
    } else {
        cosmic::applet::run::<Applet>(false)
    }
}
