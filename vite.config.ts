import path from 'path';
import { readFileSync } from 'node:fs';
import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import tailwindcss from '@tailwindcss/vite';

const pkg = JSON.parse(readFileSync(new URL('./package.json', import.meta.url), 'utf8'));

export default defineConfig(() => ({
  root: 'frontend',
  define: {
    __APP_VERSION__: JSON.stringify(pkg.version),
  },
  // .env 位于仓库根目录（与原 loadEnv(mode, '.', '') 行为一致）
  envDir: __dirname,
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
      '@': path.resolve(__dirname, './frontend/src'),
    },
  },
  test: {
    environment: 'jsdom',
    globals: true,
    include: ['src/**/*.test.{ts,tsx}'],
    // 限制并发，避免高核机器一次启动过多 worker 导致 CI 随机超时。
    pool: 'threads',
    maxWorkers: 4,
  },
}));
