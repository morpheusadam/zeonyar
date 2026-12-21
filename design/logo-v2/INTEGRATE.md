# WPyar mark v2 - integration guide

Concept: an open, friendly hand (four fingers and a thumb) with a gold spark in the palm: "WP helper/friend". Drawn from scratch with geometry primitives; it is not the WordPress "W" and not a copy of the inspiration image. Nothing here is wired into app or plugin code yet.

Palette: hand gradient #F98B2E > #EF7828 > #CF3A1F, spark #FFE08A > #FFB13D, ink #1D2327 / #2A1B10, cream #FFF7F0. Wordmark: Bitter Bold, "WP" ink + "yar" orange (outlined, no live text).

## Files here
- mark.svg, mark-mono.svg, mark-white.svg (spark is a real hole in mono/white), lockup-light.svg, lockup-dark.svg
- png/: mark 1024/512/192/48, lockups 1200
- android/: adaptive icon set (mipmap-*, foreground/background/monochrome/round/legacy, play-store-512.png, values/ic_launcher_background.xml, mipmap-anydpi-v26/ic_launcher.xml now with a monochrome layer)
- ios/AppIcon-1024.png (RGB, no alpha, cream background)
- favicon.ico (16/32/48/64), wordpress-org/ (icon 128/256, banner 772x250 and 1544x500, banner-source.svg)
- plugin/ (menu-icon.svg, menu-icon.base64.txt, logo-mark.svg), app/ (mark.svg, lockup.svg with currentColor for "WP")
- preview.png: review sheet. src/: generator (needs skia-pathops, resvg_py, fontTools, uharfbuzz, Pillow, numpy; run `git checkout -- docs/brand` then `python src/build.py <repo-root>`)
- Already updated in this commit: docs/brand/hero-light.svg, hero-dark.svg, social-preview.png

## What to replace (do this in a follow-up)
Desktop/app
1. app/src-tauri/icons/{128x128.png, 128x128@2x.png, 32x32.png, 64x64.png, Square*Logo.png, StoreLogo.png, icon.png, icon.ico, icon.icns}: regenerate from png/mark-1024.png with `cargo tauri icon` (ios/AppIcon-1024.png if a cream square is wanted).
2. Android: copy android/mipmap-* and android/values/ic_launcher_background.xml over app/src-tauri/icons/android/ (keep the names ic_launcher, ic_launcher_round, ic_launcher_foreground; the new ic_launcher_monochrome.png and the updated mipmap-anydpi-v26/ic_launcher.xml are new). dev/tools/android-brand.sh copies this folder into the generated project; the splash uses @mipmap/ic_launcher_foreground and @color/ic_launcher_background (#FFF7F0, unchanged). Verify that the script also copies the new monochrome file.
3. iOS: app/src-tauri/icons/ios/AppIcon-*.png from ios/AppIcon-1024.png (must stay without alpha).
4. app/ui/src/brand/{mark,lockup}.svg <- app/mark.svg, app/lockup.svg. Check app/ui/src/{brand.rs,logo.rs,icons.rs}, app/ui/splash.css, app/core/src/{brand.rs,logo.rs} for inlined copies of the old W.

Plugin
5. plugin/wpyar/assets/logo-mark.svg <- plugin/logo-mark.svg (inlined by logo_svg() in includes/class-wpyar-admin.php, about line 247; style in assets/admin.css .wpyar-logo).
6. Admin menu icon: replace the base64 data URI passed to add_menu_page (class-wpyar-admin.php line 44) with the contents of plugin/menu-icon.base64.txt (single black path, WordPress recolours it).
7. WordPress.org listing: upload wordpress-org/* into the plugin directory assets/ folder (icon-128x128.png, icon-256x256.png, banner-772x250.png, banner-1544x500.png).

Site and repo
8. README hero already points to docs/brand/hero-*.svg (updated). Set social-preview.png in the GitHub repo settings (upload docs/brand/social-preview.png).
9. favicon.ico: copy to any web/docs surface that uses the old one.
10. Retire the v1 set design/logo/* (brand.py is potrace/cairosvg based) once the above is done.
11. Check e2e specs dashboard-brand.spec.ts and site-logo.spec.ts for assertions about the old mark.

## Notes
- 16 px: the fingers merge slightly but the hand-with-spark still reads; use mark-mono at 16/20 px for the WP menu.
- svg_audit warns about gradients and 5 colours (the gradient master is intentional; mono and white are the flat masters) and some near-miss angles from rounded stroke geometry.
- No trademark clearance is guaranteed; run a professional trademark and reverse-image search before the repo goes public.
