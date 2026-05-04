mod app;
use app::AppModel;

fn main() -> cosmic::iced::Result {
    let default_level = std::env::var("LOG_LEVEL").unwrap_or_else(|_| "warn".to_string());
    let env = env_logger::Env::default()
        .filter_or("RUST_LOG", default_level)
        .write_style_or("LOG_STYLE", "always");

    env_logger::init_from_env(env);

    cosmic::applet::run::<AppModel>(())
}
