//! Complete `gpui_kit::component::ThemeColor` palettes compiled from Light & Dark Pajamas tokens.

use gpui_kit::{component::ThemeColor, transparent_black};

use crate::gpui_app::pajamas::tokens::{require_token_color, token_keys as k, PajamasTokens};

pub(crate) fn build_theme_colors(dark: bool) -> ThemeColor {
    let t = PajamasTokens::for_mode(dark);
    let tk = |key: &str| require_token_color(key, dark);
    let mut c = if dark { *ThemeColor::dark() } else { *ThemeColor::light() };

    // Canvas, chrome, surfaces, borders, focus & selection
    c.background = t.bg_default.hsla();
    c.foreground = t.text_default.hsla();
    c.overlay = t.bg_overlay.hsla();
    c.window_border = t.border_default.hsla();
    c.border = t.border_default.hsla();
    c.input = t.control_border.hsla();
    c.ring = t.focus_ring_outer.hsla();
    c.caret = t.brand_tanuki.hsla();
    c.title_bar = t.chrome_bg.hsla();
    c.title_bar_border = t.chrome_bg.hsla();
    c.status_bar = t.chrome_bg.hsla();
    c.status_bar_border = t.border_default.hsla();
    c.popover = t.bg_overlap.hsla();
    c.popover_foreground = t.text_default.hsla();
    c.accordion = t.bg_default.hsla();
    c.group_box = t.bg_subtle.hsla();
    c.group_box_foreground = t.text_default.hsla();
    c.description_list_label = t.bg_subtle.hsla();
    c.description_list_label_foreground = t.text_strong.hsla();
    c.drag_border = t.focus_ring_outer.hsla();
    c.drop_target = tk(k::FEEDBACK_INFO_BACKGROUND_COLOR);
    c.selection = if dark { t.status_info_bg.hsla() } else { tk(k::FEEDBACK_INFO_BACKGROUND_COLOR) };

    // Sidebar (Light sidebar_border uses border.color.default != chrome_bg; orange active indicator)
    c.sidebar = t.chrome_bg.hsla();
    c.sidebar_foreground = t.text_default.hsla();
    c.sidebar_border = t.border_default.hsla();
    c.sidebar_accent = tk(k::NAV_ITEM_SELECTED_BACKGROUND_COLOR_DEFAULT);
    c.sidebar_accent_foreground = tk(k::NAV_ITEM_SELECTED_FOREGROUND_COLOR_DEFAULT);
    c.sidebar_primary = tk(k::NAV_ITEM_SELECTED_INDICATOR_COLOR);
    c.sidebar_primary_foreground = t.btn_confirm_fg.hsla();

    // Secondary, accent, muted & buttons
    c.secondary = t.bg_subtle.hsla();
    c.secondary_hover = t.bg_strong.hsla();
    c.secondary_active = t.border_default.hsla();
    c.secondary_foreground = t.text_default.hsla();
    c.accent = t.bg_strong.hsla();
    c.accent_foreground = t.text_strong.hsla();
    c.muted = t.bg_subtle.hsla();
    c.muted_foreground = t.text_subtle.hsla();

    c.primary = t.btn_confirm_bg.hsla();
    c.primary_hover = t.btn_confirm_hover.hsla();
    c.primary_active = t.btn_confirm_active.hsla();
    c.primary_foreground = t.btn_confirm_fg.hsla();
    c.button_primary = c.primary;
    c.button_primary_hover = c.primary_hover;
    c.button_primary_active = c.primary_active;
    c.button_primary_foreground = c.primary_foreground;

    c.button = tk(k::BUTTON_DEFAULT_PRIMARY_BACKGROUND_COLOR_DEFAULT);
    c.button_hover = tk(k::BUTTON_DEFAULT_PRIMARY_BACKGROUND_COLOR_HOVER);
    c.button_active = tk(k::BUTTON_DEFAULT_PRIMARY_BACKGROUND_COLOR_ACTIVE);
    c.button_foreground = tk(k::BUTTON_DEFAULT_PRIMARY_FOREGROUND_COLOR_DEFAULT);
    c.button_secondary = tk(k::BUTTON_CONFIRM_SECONDARY_BACKGROUND_COLOR_DEFAULT);
    c.button_secondary_hover = tk(k::BUTTON_CONFIRM_SECONDARY_BACKGROUND_COLOR_HOVER);
    c.button_secondary_active = tk(k::BUTTON_CONFIRM_SECONDARY_BACKGROUND_COLOR_ACTIVE);
    c.button_secondary_foreground = tk(k::BUTTON_CONFIRM_SECONDARY_FOREGROUND_COLOR_DEFAULT);

    // Semantic statuses & status buttons
    c.danger = t.btn_danger_bg.hsla();
    c.danger_hover = t.btn_danger_hover.hsla();
    c.danger_active = tk(k::BUTTON_DANGER_PRIMARY_BACKGROUND_COLOR_ACTIVE);
    c.danger_foreground = t.btn_danger_fg.hsla();
    c.button_danger = c.danger;
    c.button_danger_hover = c.danger_hover;
    c.button_danger_active = c.danger_active;
    c.button_danger_foreground = c.danger_foreground;

    c.success = t.status_success_icon.hsla();
    c.success_hover = tk(if dark { k::COLOR_GREEN_200 } else { k::COLOR_GREEN_600 });
    c.success_active = tk(if dark { k::COLOR_GREEN_100 } else { k::COLOR_GREEN_700 });
    c.success_foreground = t.btn_confirm_fg.hsla();
    c.button_success = c.success;
    c.button_success_hover = c.success_hover;
    c.button_success_active = c.success_active;
    c.button_success_foreground = c.success_foreground;

    c.warning = t.status_warning_icon.hsla();
    c.warning_hover = tk(if dark { k::COLOR_ORANGE_200 } else { k::COLOR_ORANGE_600 });
    c.warning_active = tk(if dark { k::COLOR_ORANGE_100 } else { k::COLOR_ORANGE_700 });
    c.warning_foreground = t.btn_confirm_fg.hsla();
    c.button_warning = c.warning;
    c.button_warning_hover = c.warning_hover;
    c.button_warning_active = c.warning_active;
    c.button_warning_foreground = c.warning_foreground;

    c.info = t.status_info_icon.hsla();
    c.info_hover = tk(k::ACTION_STRONG_CONFIRM_BACKGROUND_COLOR_HOVER);
    c.info_active = tk(k::ACTION_STRONG_CONFIRM_BACKGROUND_COLOR_ACTIVE);
    c.info_foreground = t.btn_confirm_fg.hsla();
    c.button_info = c.info;
    c.button_info_hover = c.info_hover;
    c.button_info_active = c.info_active;
    c.button_info_foreground = c.info_foreground;

    // WCAG AA links in both Light (blue.700/800/900) and Dark (blue.200/100/100)
    c.link = t.text_link.hsla();
    c.link_hover = tk(if dark { k::COLOR_BLUE_100 } else { k::COLOR_BLUE_800 });
    c.link_active = tk(if dark { k::COLOR_BLUE_100 } else { k::COLOR_BLUE_900 });

    // Lists, tables & tabs
    c.list = t.bg_default.hsla();
    c.list_even = t.bg_default.hsla();
    c.list_head = t.bg_subtle.hsla();
    c.list_hover = tk(k::ACTION_NEUTRAL_BACKGROUND_COLOR_HOVER);
    c.list_active = tk(k::DROPDOWN_OPTION_BACKGROUND_COLOR_SELECTED_DEFAULT);
    c.list_active_border = t.focus_ring_outer.hsla();
    c.list_highlight_foreground = t.text_link.hsla();

    c.table = t.bg_default.hsla();
    c.table_even = t.bg_default.hsla();
    c.table_head = t.bg_default.hsla();
    c.table_head_foreground = t.text_heading.hsla();
    c.table_foot = t.bg_subtle.hsla();
    c.table_foot_foreground = t.text_subtle.hsla();
    c.table_hover = tk(k::TABLE_ROW_BACKGROUND_COLOR_HOVER);
    c.table_active = t.status_info_bg.hsla();
    c.table_active_border = t.focus_ring_outer.hsla();
    c.table_row_border = t.border_default.hsla();

    c.tab = transparent_black();
    c.tab_foreground = t.text_subtle.hsla();
    c.tab_bar = t.bg_default.hsla();
    c.tab_bar_segmented = t.bg_subtle.hsla();
    c.tab_active = t.bg_subtle.hsla();
    c.tab_active_foreground = t.text_strong.hsla();

    // Loading, switches, sliders, scrollbars & charts
    c.skeleton = tk(k::SKELETON_LOADER_BACKGROUND_COLOR);
    c.progress_bar = tk(k::PROGRESS_BAR_INDICATOR_COLOR_INFO);
    c.switch = tk(k::TOGGLE_SWITCH_TRACK_BORDER_COLOR_UNCHECKED_DEFAULT);
    c.switch_thumb = tk(k::TOGGLE_SWITCH_BACKGROUND_COLOR_CHECKED_DEFAULT);
    c.slider_bar = t.btn_confirm_bg.hsla();
    c.slider_thumb = t.bg_default.hsla();
    c.scrollbar = transparent_black();
    c.scrollbar_thumb = tk(if dark { k::COLOR_ALPHA_LIGHT_16 } else { k::COLOR_ALPHA_DARK_16 });
    c.scrollbar_thumb_hover = tk(if dark { k::COLOR_ALPHA_LIGHT_36 } else { k::COLOR_ALPHA_DARK_40 });

    c.chart_1 = tk(if dark { k::COLOR_DATA_BLUE_400 } else { k::COLOR_DATA_BLUE_500 });
    c.chart_2 = tk(if dark { k::COLOR_DATA_ORANGE_400 } else { k::COLOR_DATA_ORANGE_500 });
    c.chart_3 = tk(if dark { k::COLOR_DATA_AQUA_400 } else { k::COLOR_DATA_AQUA_500 });
    c.chart_4 = tk(if dark { k::COLOR_DATA_GREEN_400 } else { k::COLOR_DATA_GREEN_500 });
    c.chart_5 = tk(if dark { k::COLOR_DATA_MAGENTA_400 } else { k::COLOR_DATA_MAGENTA_500 });
    c.chart_bullish = t.status_success_icon.hsla();
    c.chart_bearish = t.status_danger_icon.hsla();
    c.chart_grid = tk(k::CHART_AXIS_LINE_COLOR);

    c.red = tk(k::COLOR_RED_500);
    c.red_light = tk(k::COLOR_RED_300);
    c.green = tk(k::COLOR_GREEN_500);
    c.green_light = tk(k::COLOR_GREEN_300);
    c.blue = tk(k::COLOR_BLUE_500);
    c.blue_light = tk(k::COLOR_BLUE_300);
    c.yellow = tk(k::COLOR_ORANGE_400);
    c.yellow_light = tk(k::COLOR_ORANGE_200);
    c.magenta = tk(k::COLOR_DATA_MAGENTA_500);
    c.magenta_light = tk(k::COLOR_DATA_MAGENTA_300);
    c.cyan = tk(k::COLOR_DATA_AQUA_500);
    c.cyan_light = tk(k::COLOR_DATA_AQUA_300);
    c
}
