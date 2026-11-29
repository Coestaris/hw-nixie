use std::{env, fs, path::PathBuf};

use chrono::{Datelike, Local};

fn main() {
    println!("cargo::rerun-if-env-changed=SOURCE_DATE_EPOCH");
    println!("cargo::rerun-if-env-changed=TZ");

    let build = build_info_build::build_script().build();
    let date = build.timestamp.with_timezone(&Local).date_naive();
    assert!(
        (2000..=2099).contains(&date.year()),
        "build year outside RTC range"
    );

    let compile_date = date.format("(%Y, %-m, %-d, DayOfWeek::%A)").to_string();
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo output directory"));
    // build-info-build watches all .rs files, including generated ones under target.
    fs::write(out_dir.join("compile_date.inc"), compile_date).expect("write RTC compile date");
}
