import js from '@eslint/js';
import tseslint from 'typescript-eslint';
import reactHooks from 'eslint-plugin-react-hooks';
import reactRefresh from 'eslint-plugin-react-refresh';

export default tseslint.config(
  { ignores: ['dist', 'build', 'node_modules', 'frontend/dist', 'frontend/src/generated'] },
  {
    files: ['frontend/src/**/*.{ts,tsx}'],
    extends: [js.configs.recommended, ...tseslint.configs.recommended],
    languageOptions: {
      ecmaVersion: 2022,
      sourceType: 'module',
    },
    plugins: {
      'react-hooks': reactHooks,
      'react-refresh': reactRefresh,
    },
    rules: {
      ...reactHooks.configs.recommended.rules,
      // react-hooks 7 引入 React Compiler 规则；存量代码未按编译器约束重写，
      // 先降为 warning（lint --quiet 不计），后续按模块收敛。
      'react-hooks/immutability': 'warn',
      'react-hooks/purity': 'warn',
      'react-hooks/refs': 'warn',
      'react-hooks/set-state-in-effect': 'warn',
      'react-hooks/static-components': 'warn',
      'react-refresh/only-export-components': 'warn',
      // 存量代码存在大量显式 any（64 处），error=0 门槛下先以 warning 提示，
      // 后续改动逐步收敛（见 engineering-foundation design.md D2）。
      '@typescript-eslint/no-explicit-any': 'warn',
      '@typescript-eslint/no-unused-vars': ['warn', { argsIgnorePattern: '^_' }],
    },
  },
  {
    // 统一前端日志出口：业务源码禁止直接调用 console（见 AGENTS.md Debug 日志规范）。
    files: ['frontend/src/**/*.{ts,tsx}'],
    ignores: ['frontend/src/utils/logger.ts', 'frontend/src/**/*.test.{ts,tsx}'],
    rules: {
      'no-console': 'error',
    },
  },
  {
    // 持久化边界：禁止绕过 utils/storage.ts 直接访问 localStorage。
    // 背景：search history 曾被两个模块用同一 key 写不同格式，导致渲染期崩溃。
    files: ['frontend/src/**/*.{ts,tsx}'],
    ignores: ['frontend/src/utils/storage.ts', 'frontend/src/**/*.test.{ts,tsx}'],
    rules: {
      'no-restricted-globals': [
        'error',
        {
          name: 'localStorage',
          message: '请通过 frontend/src/utils/storage.ts 的 STORAGE_KEYS/readJson/writeJson 访问持久化数据。',
        },
      ],
      'no-restricted-syntax': [
        'error',
        {
          selector: "MemberExpression[object.name='window'][property.name='localStorage']",
          message: '请通过 frontend/src/utils/storage.ts 访问持久化数据，禁止 window.localStorage。',
        },
      ],
    },
  },
);
