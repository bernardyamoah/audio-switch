# The install window, for dmgbuild (build.sh --zip). Not hide_extensions: it marks the app, and the strict signature check then fails.
import os

app = defines["app"]
name = os.path.basename(app)
files, symlinks = [app], {"Applications": "/Applications"}
format, filesystem = "UDZO", "HFS+"
background = "design/install.tiff"
# 28 for the title bar
window_rect, default_view = ((300, 300), (660, 440 + 28)), "icon-view"
show_status_bar = show_tab_view = show_toolbar = show_pathbar = show_sidebar = False
icon_size, text_size, arrange_by = 128, 13, None
icon_locations = {name: (180, 176), "Applications": (480, 176)}
