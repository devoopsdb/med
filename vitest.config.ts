import { defineConfig } from "vitest/config";
import { svelte } from "@sveltejs/vite-plugin-svelte";

// Отдельный конфиг, чтобы тестовое окружение не влияло на сборку приложения.
// `browser`-условие переключает Svelte 5 с серверной сборки на клиентскую:
// без него mount() падает с lifecycle_function_unavailable.
export default defineConfig({
  plugins: [svelte()],
  resolve: {
    conditions: ["browser"],
  },
  test: {
    environment: "jsdom",
    include: ["src/**/*.test.ts"],
    // Язык тестов фиксируется явно, а не наследуется от значения по умолчанию.
    setupFiles: ["./src/test-setup.ts"],
  },
});
