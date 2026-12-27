# Spec Delta

## ADDED Requirements

### Requirement: 书签操作按锚点解析后的物理行寻址

`UpdateBookmarkComment` 与 `ToggleBookmark` MUST 以书签锚点解析后的物理行作为唯一寻址依据：`UpdateBookmarkComment` 仅更新解析后行号等于请求行号的书签；旧存储键行号若已被锚点重定位到其他物理行，对该旧行号的更新/注释操作 MUST NOT 作用到已重定位书签。对旧存储键行号（当前无书签的新内容行）调用 `ToggleBookmark` MUST 在该行新增书签并保留已重定位书签（先将其存储键/锚点迁移到解析后的物理行），MUST NOT 删除或覆盖已重定位书签；无法安全迁移（目标行已占用或无法解析）时 MUST 保持书签集合不变。

#### Scenario: 旧存储键行号更新注释不误改

- **WHEN** 第 1 行添加书签后文件头插入 `header`，书签解析到第 2 行；随后对第 1 行调用 `UpdateBookmarkComment("wrong")`
- **THEN** 书签仍为 1 条、`lineIndex=2`、注释保持原值（空字符串）

#### Scenario: 旧存储键行号切换与重定位书签共存

- **WHEN** 上述状态下对第 1 行调用 `ToggleBookmark`
- **THEN** 第 1 行新增一条书签，原第 2 行书签保留，`GetBookmarks` 返回两条（`lineIndex=1` 与 `lineIndex=2`，注释均为空）
- **AND** 再次对第 1 行调用 `ToggleBookmark` 只移除第 1 行书签，第 2 行书签仍保留
