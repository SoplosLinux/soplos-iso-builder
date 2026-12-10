# Soplos Linux GRUB2 Theme (v2)
# Author: Sergi Perich

title-text: ""
desktop-image: "background.png"
desktop-color: "#0d0e12"
terminal-font: "DejaVu Sans Mono Regular 14"
terminal-box: "menu_*.png"
terminal-left: "10%"
terminal-top: "10%"
terminal-width: "80%"
terminal-height: "80%"
terminal-border: "10"

+ label {
    top = 56%
    left = 0%
    width = 100%
    align = "center"
    text = "{welcomeText}"
    color = "#cbd5e1"
    font = "Noto Sans Regular 18"
}

+ boot_menu {
    left = 24%
    top = 62%
    width = 52%
    height = 24%

    item_font = "Noto Sans Regular 18"
    item_color = "#cbd5e1"
    selected_item_font = "Noto Sans Bold 18"
    selected_item_color = "#ffffff"

    icon_width = 32
    icon_height = 32
    item_icon_space = 14
    item_height = 34
    item_padding = 8
    item_spacing = 10

    menu_pixmap_style = "menu_*.png"
    selected_item_pixmap_style = "select_*.png"
}

+ label {
    id = "__timeout__"
    top = 89%
    left = 0%
    width = 100%
    align = "center"
    text = "Booting in %d s"
    color = "#fbbf24"
    font = "Noto Sans Regular 14"
}

+ label {
    top = 94%
    left = 0%
    width = 100%
    align = "center"
    text = "Up/Down: Select   |   Enter: Boot   |   E: Edit   |   C: Console"
    color = "#9ca3af"
    font = "Noto Sans Regular 14"
}
