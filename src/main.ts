import "@fontsource/inter/300.css";
import "@fontsource/inter/400.css";
import "@fontsource/inter/600.css";
import "@fontsource/inter/700.css";
import "./app.css";
import { mount } from "svelte";
import App from "./App.svelte";
import { getSettings, setLanguage } from "./lib/api";
import { isLocale, setLocale } from "./lib/i18n/index.svelte";

/**
 * Язык читается до первого рендера, иначе окно мигнёт языком по умолчанию.
 * `get_settings` только читает: испорченный файл чинит один `set_language`,
 * поэтому писатель остаётся один.
 */
async function boot() {
  let language = "az";
  let state = "missing";
  try {
    const settings = await getSettings();
    language = settings.language;
    state = settings.settings_state;
  } catch {
    // Настройки недоступны — окно всё равно должно открыться.
  }

  const locale = isLocale(language) ? language : "az";
  setLocale(locale);

  if (state !== "ok") {
    try {
      await setLanguage(locale);
    } catch {
      // Файл не записался: язык действует до конца сессии.
    }
  }

  mount(App, { target: document.getElementById("app")! });
}

void boot();
