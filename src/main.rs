mod app;
use app::AppModel;

fn main() -> cosmic::iced::Result {
    let env = env_logger::Env::default()
        .filter_or("LOG_LEVEL", "warn")
        .write_style_or("LOG_STYLE", "always");

    env_logger::init_from_env(env);

    cosmic::applet::run::<AppModel>(())
}
