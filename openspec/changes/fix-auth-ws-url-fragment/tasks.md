# Tasks

## 1. 复现（红）

- [x] 1.1 `auth.test.ts` 新增 fragment 用例；初始 token 追加在 `#frag` 之后。

## 2. 实现

- [x] 2.1 `authWebSocketUrl` 拆分 fragment，在 base 追加编码 token 后拼回 fragment。

## 3. 验证

- [x] 3.1 目标 vitest 5 passed。
- [x] 3.2 `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run protocol:check`、`npm run build` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。
