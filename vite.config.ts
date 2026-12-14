import path from 'path';
import { readFileSync } from 'node:fs';
import { availableParallelism } from 'node:os';
import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import tailwindcss from '@tailwindcss/vite';
import { resolveMaxWorkers } from './frontend/src/test/workers.ts';

const pkg = JSON.parse(readFileSync(new URL('./package.json', import.meta.url), 'utf8'));

export default defineConfig(() => ({
  root: 'frontend',
  define: {
    __APP_VERSION__: JSON.stringify(pkg.version),
  },
  // .env 位于仓库根目录（与原 loadEnv(mode, '.', '') 行为一致）
  envDir: import.meta.dirname,
  server: {
    port: 3000,
    host: '0.0.0.0',
    proxy: {
      '/api': {
        target: 'http://127.0.0.1:12345',
        changeOrigin: true,
      },
      '/ws': {
        target: 'ws://127.0.0.1:12345',
        ws: true,
      },
    },
  },
  plugins: [react(), tailwindcss()],
  build: {
    outDir: '../dist',
    emptyOutDir: true,
    rollupOptions: {
      output: {
        // 所有第三方依赖放在同一个 vendor chunk。
        // 之前拆 react-vendor/dockview 时，react-dom 依赖的 use-sync-external-store
        // 落在 vendor，形成 react-vendor ↔ vendor 循环依赖，生产构建首屏报
        // "Cannot read properties of undefined (reading 'forwardRef')"。
        manualChunks(id) {
          return id.includes('node_modules') ? 'vendor' : undefined;
        },
      },
    },
  },
  resolve: {
    alias: {
      '@': path.resolve(import.meta.dirname, './frontend/src'),
    },
  },
  test: {
    environment: 'jsdom',
    globals: true,
    include: ['src/**/*.test.{ts,tsx}'],
    // CI 固定 4，避免 2 核 runner 超卖；本地按可用 CPU 提升并发（上限 12、保底 4）。
    pool: 'threads',
    maxWorkers: resolveMaxWorkers(Boolean(process.env.CI), availableParallelism()),
    coverage: {
      provider: 'v8',
      reporter: ['text-summary', 'lcov'],
      reportsDirectory: '../coverage',
      include: ['src/**/*.{ts,tsx}'],
      exclude: ['src/**/*.test.{ts,tsx}', 'src/test/**'],
      // 未导入的文件也要进入报告，否则改动文件无测试时 diff-cover 会视为“无覆盖信息”而跳过
      all: true,
    },
  },
}));
