pub(super) use platform::format_timestamp;

#[cfg(not(target_family = "wasm"))]
mod platform {
    use chrono::{Datelike, Local, Offset, TimeZone, Timelike};
    use icu_datetime::{
        fieldsets::YMDT,
        input::{Date, DateTime, Time},
        options::{TimePrecision, YearStyle},
        DateTimeFormatter,
    };
    use icu_locale_core::{locale, Locale};

    thread_local! {
        static FORMATTER: Option<DateTimeFormatter<YMDT>> = {
            let locale = sys_locale::get_locale()
                .and_then(|locale| locale.parse().ok())
                .unwrap_or(locale!("en-US"));
            formatter(locale)
        };
    }

    fn formatter(locale: Locale) -> Option<DateTimeFormatter<YMDT>> {
        let fields = YMDT::medium()
            .with_year_style(YearStyle::Full)
            .with_time_precision(TimePrecision::Minute);
        DateTimeFormatter::try_new(locale.into(), fields).ok()
    }

    pub(in super::super) fn format_timestamp(timestamp_ms: u64) -> Option<String> {
        FORMATTER.with(|formatter| format_in(timestamp_ms, &Local, formatter.as_ref()?))
    }

    fn format_in(
        timestamp_ms: u64,
        zone: &impl TimeZone,
        formatter: &DateTimeFormatter<YMDT>,
    ) -> Option<String> {
        let utc = chrono::DateTime::from_timestamp_millis(timestamp_ms.try_into().ok()?)?;
        let local = utc
            .naive_utc()
            .checked_add_offset(zone.offset_from_utc_datetime(&utc.naive_utc()).fix())?;
        let date = Date::try_new_iso(local.year(), local.month() as u8, local.day() as u8).ok()?;
        let time = Time::try_new(local.hour() as u8, local.minute() as u8, 0, 0).ok()?;
        Some(formatter.format(&DateTime { date, time }).to_string())
    }

    #[test]
    fn formats_the_local_day_and_time_with_a_full_year() {
        // 2026-12-15 01:42 UTC.
        let timestamp = 1_797_298_920_000;
        let us = formatter(locale!("en-US")).unwrap();
        let west = chrono::FixedOffset::west_opt(5 * 3600).unwrap();
        let formatted = format_in(timestamp, &west, &us).unwrap();
        assert!(formatted.contains("Dec 14, 2026"), "{formatted}");
        assert!(
            formatted
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .contains("8:42 PM"),
            "{formatted}"
        );

        let gb = formatter(locale!("en-GB")).unwrap();
        let east = chrono::FixedOffset::east_opt(3600).unwrap();
        let formatted = format_in(timestamp, &east, &gb).unwrap();
        assert!(formatted.contains("15 Dec 2026"), "{formatted}");
        assert!(formatted.contains("02:42"), "{formatted}");
    }
}

#[cfg(target_family = "wasm")]
mod platform {
    use std::cell::RefCell;

    use wasm_bindgen::JsValue;
    use web_sys::js_sys::{
        Array, Date,
        Intl::{
            DateTimeFormat, DateTimeFormatOptions, DayFormat, MonthFormat, NumericFormat,
            YearFormat,
        },
    };

    const DATE_FONT_CODEPOINTS: &[u32] =
        include!(concat!(env!("OUT_DIR"), "/date_font_codepoints.rs"));

    thread_local! {
        static FORMATTER: RefCell<DateTimeFormat> =
            RefCell::new(DateTimeFormat::new(&Array::new(), &options()));
    }

    fn options() -> DateTimeFormatOptions {
        let options = DateTimeFormatOptions::new();
        options.set_year(YearFormat::Numeric);
        options.set_month(MonthFormat::Short);
        options.set_day(DayFormat::Numeric);
        options.set_hour(NumericFormat::Numeric);
        options.set_minute(NumericFormat::TwoDigit);
        options
    }

    pub(in super::super) fn format_timestamp(timestamp_ms: u64) -> Option<String> {
        FORMATTER.with(|formatter| format_in(timestamp_ms, &formatter.borrow()))
    }

    fn format_in(timestamp_ms: u64, formatter: &DateTimeFormat) -> Option<String> {
        let timestamp = JsValue::from_f64(timestamp_ms as f64);
        let localized = formatter
            .format()
            .call1(&JsValue::UNDEFINED, &timestamp)
            .ok()?
            .as_string()?;
        if localized.chars().all(|character| {
            character.is_whitespace()
                || DATE_FONT_CODEPOINTS
                    .binary_search(&u32::from(character))
                    .is_ok()
        }) {
            return Some(localized);
        }

        let local = Date::new(&timestamp);
        Some(format!(
            "{:04}-{:02}-{:02} {:02}:{:02}",
            local.get_full_year(),
            local.get_month() + 1,
            local.get_date(),
            local.get_hours(),
            local.get_minutes(),
        ))
    }

    #[cfg(test)]
    pub(in super::super) fn with_test_locale(locale: &str, test: impl FnOnce()) {
        struct RestoreFormatter(DateTimeFormat);
        impl Drop for RestoreFormatter {
            fn drop(&mut self) {
                FORMATTER.set(self.0.clone());
            }
        }

        let locales = Array::of1(&JsValue::from_str(locale));
        let _restore =
            RestoreFormatter(FORMATTER.replace(DateTimeFormat::new(&locales, &options())));
        test();
    }

    #[cfg(test)]
    #[wasm_bindgen_test::wasm_bindgen_test]
    fn formats_the_local_day_and_time_with_a_full_year() {
        let locales = Array::of1(&JsValue::from_str("en-US"));
        let options = options();
        options.set_time_zone("America/New_York");
        let formatter = DateTimeFormat::new(&locales, &options);
        let formatted = format_in(1_797_298_920_000, &formatter).unwrap();
        assert!(formatted.contains("Dec 14, 2026"), "{formatted}");
        assert!(
            formatted
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .contains("8:42 PM"),
            "{formatted}"
        );
    }
}

#[cfg(all(target_family = "wasm", test))]
pub(super) use platform::with_test_locale;

pub(super) fn elapsed_label(total_seconds: u64) -> String {
    let hours = total_seconds / 3600;
    let minutes = total_seconds / 60 % 60;
    let seconds = total_seconds % 60;
    match (hours, minutes) {
        (0, 0) => format!("{seconds}s"),
        (0, _) => format!("{minutes}m {seconds:02}s"),
        _ => format!("{hours}h {minutes:02}m {seconds:02}s"),
    }
}
