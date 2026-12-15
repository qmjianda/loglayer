# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `tests/unit/test_bookmark_index_validation.py`：
  - 图层过滤负键与非字符串注释；`toggle`/`set_comment` 拒绝负值/布尔/非整数。
  - FileBridge 拒绝 -1、行数、布尔索引；合法索引正常切换。
  - 注入 -1/99 书签后 `get_bookmarks` 只返回有效行，`get_nearest` prev/next 不返回 -1。
  - 越界书签注释更新不新增/不修改；合法书签注释可更新。
- [x] 1.2 运行目标测试确认失败（红）。

## 2. 实现

- [x] 2.1 `BookmarkLayer` 构造/切换/注释/最近导航增加范围与类型校验。
- [x] 2.2 `BookmarkPipeline` 的 toggle/comment/get/nearest 增加行数与类型校验。
- [x] 2.3 保持旧列表格式兼容与现有合法书签行为不变。

## 3. 验证与收尾

- [x] 3.1 目标测试先红后绿；全量 `python3 -m pytest -q` 连续两次通过
- [x] 3.2 `ruff check backend tests tools`
- [x] 3.3 `openspec-cn validate fix-bookmark-index-validation --strict` 并归档，主规范纳入同一 PR
