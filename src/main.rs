fn main() {
    #[cfg(target_os = "android")]
    {
        android_logger::init_once(
            android_logger::Config::default()
                .with_max_level(log::LevelFilter::Info)
                .with_tag("CalorieCup"),
        );
    }

    let _ = dotenvy::dotenv();
    dioxus::launch(calorie_cup::app::App);
}
