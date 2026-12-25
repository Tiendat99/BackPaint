/// Lightweight, zero-dependency internationalization for BackPaint.
/// Supports English (en), Vietnamese (vi), Simplified Chinese (zh), and Japanese (ja).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    En,
    Vi,
    Zh,
    Ja,
}

impl Lang {
    pub const ALL: &'static [(&'static str, &'static str)] = &[
        ("auto", "Auto"),
        ("en", "English"),
        ("vi", "Tiếng Việt"),
        ("zh", "中文"),
        ("ja", "日本語"),
    ];

    pub fn from_config(code: &str) -> Self {
        match code.trim().to_ascii_lowercase().as_str() {
            "en" => Self::En,
            "vi" => Self::Vi,
            "zh" | "zh-cn" | "zh-tw" => Self::Zh,
            "ja" => Self::Ja,
            _ => Self::detect_system(),
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Vi => "vi",
            Self::Zh => "zh",
            Self::Ja => "ja",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Vi => "Tiếng Việt",
            Self::Zh => "中文",
            Self::Ja => "日本語",
        }
    }

    #[cfg(target_os = "windows")]
    pub fn detect_system() -> Self {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetUserDefaultUILanguage() -> u16;
        }
        let lang_id = unsafe { GetUserDefaultUILanguage() };
        let primary = lang_id & 0x03FF;
        match primary {
            0x2A => Self::Vi, // LANG_VIETNAMESE
            0x04 => Self::Zh, // LANG_CHINESE
            0x11 => Self::Ja, // LANG_JAPANESE
            _ => Self::En,
        }
    }

    #[cfg(not(target_os = "windows"))]
    pub fn detect_system() -> Self {
        let env_lang = std::env::var("LC_ALL")
            .or_else(|_| std::env::var("LANG"))
            .unwrap_or_default()
            .to_ascii_lowercase();
        if env_lang.starts_with("vi") {
            Self::Vi
        } else if env_lang.starts_with("zh") {
            Self::Zh
        } else if env_lang.starts_with("ja") {
            Self::Ja
        } else {
            Self::En
        }
    }
}

/// Centralized localized strings for UI, system tray, and desktop context menu.
#[derive(Debug, Clone, Copy)]
pub struct Strings {
    // Menu / Tray / Common actions
    pub open_app: &'static str,
    pub new_wallpaper: &'static str,
    pub prev_wallpaper: &'static str,
    pub next_wallpaper: &'static str,
    pub save_favorite: &'static str,
    pub toggle_desktop_icons: &'static str,
    pub toggle_pause: &'static str,
    pub quit: &'static str,

    // Desktop Tweaks & Overlay
    pub time_of_day_filter: &'static str,
    pub time_of_day_desc: &'static str,
    pub overlay_enabled: &'static str,
    pub overlay_clock: &'static str,
    pub overlay_date: &'static str,
    pub overlay_reminder: &'static str,
    pub stretch_reminder_text: &'static str,

    // Settings groups
    pub language: &'static str,
    pub desktop_tweaks: &'static str,
    pub icons_toggled: &'static str,
    pub favorite_saved: &'static str,
}

impl Strings {
    pub fn get(lang: Lang) -> Self {
        match lang {
            Lang::En => Self {
                open_app: "Open BackPaint",
                new_wallpaper: "New Wallpaper",
                prev_wallpaper: "← Previous",
                next_wallpaper: "Next →",
                save_favorite: "★ Save to Favorites",
                toggle_desktop_icons: "Toggle Desktop Icons",
                toggle_pause: "Pause Auto-Change",
                quit: "Quit",
                time_of_day_filter: "Time-of-day dynamic filter",
                time_of_day_desc: "Subtly adjusts warmth and brightness by hour",
                overlay_enabled: "Wallpaper overlay (0% background CPU)",
                overlay_clock: "Show clock",
                overlay_date: "Show date",
                overlay_reminder: "Back Pain stretch reminder",
                stretch_reminder_text: "Stretch your back! Stand up for 30s",
                language: "Language",
                desktop_tweaks: "Desktop Tweaks",
                icons_toggled: "Desktop icons toggled",
                favorite_saved: "Saved to Favorites",
            },
            Lang::Vi => Self {
                open_app: "Mở BackPaint",
                new_wallpaper: "Hình nền mới",
                prev_wallpaper: "← Ảnh trước",
                next_wallpaper: "Ảnh tiếp →",
                save_favorite: "★ Lưu yêu thích",
                toggle_desktop_icons: "Ẩn/hiện Desktop Icons",
                toggle_pause: "Tạm dừng tự động đổi",
                quit: "Thoát",
                time_of_day_filter: "Lọc màu theo giờ trong ngày",
                time_of_day_desc: "Tự chỉnh độ ấm và độ sáng dịu mắt theo khung giờ",
                overlay_enabled: "Overlay trên hình nền (0% CPU chạy nền)",
                overlay_clock: "Hiện đồng hồ",
                overlay_date: "Hiện ngày tháng",
                overlay_reminder: "Nhắc giãn lưng (Back Pain)",
                stretch_reminder_text: "Giãn lưng đi bạn ơi! Đứng dậy 30 giây",
                language: "Ngôn ngữ",
                desktop_tweaks: "Tùy biến Desktop",
                icons_toggled: "Đã ẩn/hiện Desktop Icons",
                favorite_saved: "Đã lưu vào Yêu thích",
            },
            Lang::Zh => Self {
                open_app: "打开 BackPaint",
                new_wallpaper: "更换新壁纸",
                prev_wallpaper: "← 上一张",
                next_wallpaper: "下一张 →",
                save_favorite: "★ 收藏壁纸",
                toggle_desktop_icons: "显示/隐藏桌面图标",
                toggle_pause: "暂停自动切换",
                quit: "退出",
                time_of_day_filter: "分时段动态滤镜",
                time_of_day_desc: "根据时间自动调节色温与亮度",
                overlay_enabled: "壁纸叠加信息（后台 0% CPU）",
                overlay_clock: "显示时钟",
                overlay_date: "显示日期",
                overlay_reminder: "护腰拉伸提醒 (Back Pain)",
                stretch_reminder_text: "该拉伸一下腰背啦！站起来活动 30 秒",
                language: "语言",
                desktop_tweaks: "桌面小工具",
                icons_toggled: "已切换桌面图标显示",
                favorite_saved: "已保存到收藏夹",
            },
            Lang::Ja => Self {
                open_app: "BackPaint を開く",
                new_wallpaper: "新しい壁紙",
                prev_wallpaper: "← 前の壁紙",
                next_wallpaper: "次の壁紙 →",
                save_favorite: "★ お気に入りに保存",
                toggle_desktop_icons: "デスクトップアイコン表示切替",
                toggle_pause: "自動変更を一時停止",
                quit: "終了",
                time_of_day_filter: "時間帯ダイナミックフィルター",
                time_of_day_desc: "時間帯に合わせて色温度と明るさを自動調整",
                overlay_enabled: "壁紙オーバーレイ（バックグラウンドCPU 0%）",
                overlay_clock: "時計を表示",
                overlay_date: "日付を表示",
                overlay_reminder: "腰痛ストレッチリマインダー",
                stretch_reminder_text: "背中を伸ばそう！30秒立って休憩",
                language: "言語",
                desktop_tweaks: "デスクトップ調整",
                icons_toggled: "デスクトップアイコンを切替ました",
                favorite_saved: "お気に入りに保存しました",
            },
        }
    }
}

/// Humorous, relatable anti-back-pain reminders (stretch, water, bathroom, posture, eyes).
pub fn funny_reminders(lang: Lang) -> &'static [&'static str] {
    match lang {
        Lang::En => &[
            "Back Pain't check: un-shrimp your spine!",
            "Stand up & stretch for 30s before your back files a complaint.",
            "Drink a glass of water. Your discs are thirsty too!",
            "Bathroom break check! Don't hold it like a hero.",
            "Roll your shoulders back and relax that jaw.",
            "Look 20 feet away for 20s — give your eyes a break.",
        ],
        Lang::Vi => &[
            "Check dáng ngồi nào! Đừng cong lưng như con tôm nữa 🦐",
            "Đứng dậy vươn vai 30s kẻo cột sống nộp đơn nghỉ việc!",
            "Uống ngụm nước đi bạn ơi, đĩa đệm cũng khô rang rồi 💧",
            "Đi đái cái cho nhẹ người, đừng nhịn nữa!",
            "Thả lỏng vai xuống, nhả khớp hàm ra nào.",
            "Nhìn xa 6 mét trong 20 giây cho mắt đỡ mỏi.",
        ],
        Lang::Zh => &[
            "坐姿警告！别再弯成一只虾米啦 🦐",
            "站起来伸个懒腰 30 秒，别等腰椎递交辞职信！",
            "喝口水吧，椎间盘也快渴干了 💧",
            "该去上个厕所啦，别硬憋着！",
            "沉肩放松，顺便松开紧咬的牙关。",
            "远眺 20 秒，让眼睛休息一下。",
        ],
        Lang::Ja => &[
            "姿勢チェック！エビみたいに丸まってない？ 🦐",
            "30秒立ってストレッチ！腰がストライキ起こす前に。",
            "水を一杯飲もう。椎間板も乾いてるよ 💧",
            "トイレ休憩タイム！我慢は禁物。",
            "肩の力を抜いて、深呼吸しよう。",
            "20秒ほど遠くを見て目を休ませよう。",
        ],
    }
}

pub fn random_reminder(lang: Lang) -> &'static str {
    let list = funny_reminders(lang);
    let idx = (rand::random::<u64>() as usize) % list.len();
    list[idx]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_config_maps_known_codes() {
        assert_eq!(Lang::from_config("en"), Lang::En);
        assert_eq!(Lang::from_config("vi"), Lang::Vi);
        assert_eq!(Lang::from_config("zh"), Lang::Zh);
        assert_eq!(Lang::from_config("zh-CN"), Lang::Zh);
        assert_eq!(Lang::from_config("ja"), Lang::Ja);
    }

    #[test]
    fn all_languages_have_non_empty_strings() {
        for lang in [Lang::En, Lang::Vi, Lang::Zh, Lang::Ja] {
            let s = Strings::get(lang);
            assert!(!s.open_app.is_empty());
            assert!(!s.new_wallpaper.is_empty());
            assert!(!s.prev_wallpaper.is_empty());
            assert!(!s.next_wallpaper.is_empty());
            assert!(!s.toggle_desktop_icons.is_empty());
            assert!(!s.stretch_reminder_text.is_empty());
        }
    }
}
