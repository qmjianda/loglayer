# Tasks

## 1. lucide-react 1.x

- [x] 1.1 `npm install lucide-react@^1.91.0`
- [x] 1.2 `npx tsc --noEmit` + `npm run build`
- [x] 1.3 图标相关测试 11 passed

## 2. dockview 8.x

- [x] 2.1 `npm install dockview@^8.11.1 dockview-react@^8.11.1`
- [x] 2.2 `npx tsc --noEmit` + `npm run build`
- [x] 2.3 EditorArea 6 例通过（split e2e 最终验证）

## 3. Vite 8.x

- [x] 3.1 `npm install -D vite@^8.4.2 @vitejs/plugin-react@^6.3.1`（同步 Tailwind 4.3.5）
- [x] 3.2 `engines.node` 更新为 `^20.19.0 || >=22.12.0`；CI 20/22 满足
- [x] 3.3 `npm run build` 通过（Rolldown 5.82s）

## 4. ESLint 10.x / TypeScript 7.x

- [x] 4.1 `npm install -D eslint@^10.17.0 @eslint/js@^10.0.1 typescript-eslint@^8.75.0`
- [x] 4.2 `npm run lint` + `npx tsc --noEmit`（修复 2 处 no-useless-assignment；react-hooks 7 新规则降为 warning）
- [ ] 4.3 `typescript@7` 阻塞：typescript-eslint 8.75 peer 为 `>=4.8.4 <6.1.0`，待上游支持后单独升级

## 5. 最终验证

- [x] 5.1 `npm test` 全绿（78 files / 406 tests）
- [x] 5.2 `npm run e2e` 58 passed（222.21s）
- [x] 5.3 记录：TypeScript 7 暂缓（typescript-eslint peer 限制）；react-hooks 新规则按 warning 渐进收敛

## 6. 收尾

- [x] 6.1 `openspec-cn validate dependency-major-upgrades --strict`
- [x] 6.2 归档变更
