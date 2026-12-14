// Единственный источник номера версии — package.json; тот же файл читает Tauri.
import { version } from "../../package.json";

/** Номер версии приложения без префикса (`1.0.0`); метка в оболочке добавляет `v`. */
export const APP_VERSION = version;
