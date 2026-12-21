import { defineConfig, devices } from "@playwright/test";

// Pixel 7 profile, Persian locale (RTL). The UI is the real trunk build served statically;
// Tauri IPC is mocked in the page (mock-tauri.js), so no phone and no WordPress are needed.
export default defineConfig({
  testDir: "./specs",
  outputDir: "./.results",
  timeout: 30_000,
  expect: { timeout: 5_000 },
  fullyParallel: true,
  workers: 2,
  reporter: [["list"]],
  use: {
    ...devices["Pixel 7"],
    locale: "fa-IR",
    baseURL: "http://127.0.0.1:18770",
    trace: "off",    colorScheme: "dark",
  },
  projects: [
    { name: "pixel7-rtl" },
    // Android-WebView-like touch device (tap() only). A WebKit project needs root-installed system libs (npx playwright install-deps), so it is not enabled here.
    { name: "android-touch", use: { ...devices["Pixel 5"], hasTouch: true, isMobile: true, locale: "fa-IR" } },
  ],
  webServer: {
    command: "python3 -m http.server 18770 --bind 127.0.0.1 --directory .dist",
    url: "http://127.0.0.1:18770/index.html",
    reuseExistingServer: true,
    timeout: 30_000,
  },
});
