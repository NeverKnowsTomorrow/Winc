//! Markdown 预览拖动把手上、下方插入块按钮的测试：显示时机、钉住单元、回写与边界。

use super::blank_lines::press;
use super::*;
use crate::app::Hover;
use crate::app::preview::markdown::drag::{Element, Side};
use winc_preview::markdown::Block;
use winit::keyboard::NamedKey;

/// 打开拖动测试文档，并显式打开默认关闭的拖动开关。
fn insert_doc(name: &str, text: &str) -> (App, PathBuf) {
    let (mut app, dir) = live_doc(name, text);
    app.config.markdown_drag = Some(true);
    settle(&mut app);
    (app, dir)
}

/// 返回单元把手中心（窗口坐标）。
fn handle(app: &App, element: Element) -> (f32, f32) {
    let rect = app
        .preview
        .markdown
        .handle_rect(app, element)
        .expect("应显示把手");
    (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0)
}

/// 把鼠标移到单元的把手上并绘制，返回把手中心。
fn hover(app: &mut App, element: Element) -> (f32, f32) {
    let (x, y) = handle(app, element);
    app.on_mouse_move(x, y);
    paint(app);
    (x, y)
}

/// 返回第 `block` 块正文中的一点（窗口坐标）。
fn body(app: &App, block: usize) -> (f32, f32) {
    let laid = app.preview.markdown.layout.as_ref().unwrap();
    let area = app.preview.markdown.area;
    let top = area.y - app.preview.markdown.scroll() + laid.pad + laid.tops[block];
    (
        laid.left + 30.0,
        top + laid.blocks[block].block.height / 2.0,
    )
}

/// 返回钉住单元的上/下插入按钮中心（窗口坐标）。
fn button(app: &App, element: Element, side: Side) -> (f32, f32) {
    let (above, below) = app
        .preview
        .markdown
        .insert_button_rects(app, element)
        .expect("按钮组应存在");
    let rect = match side {
        Side::Above => above,
        Side::Below => below,
    };
    (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0)
}

/// 光标是否停在一个真正的空段落块上：所在行为空，且是文首或前一行也为空（块间第一个空行只是分隔）。
fn caret_on_empty_paragraph(app: &App) -> bool {
    let at = app.live_caret_source().unwrap();
    let text = doc_text(app);
    let line_start = text[..at].rfind('\n').map_or(0, |p| p + 1);
    let line_end = text[at..].find('\n').map_or(text.len(), |p| at + p);
    if !text[line_start..line_end].trim().is_empty() {
        return false;
    }
    if line_start == 0 {
        return true;
    }
    let previous = &text[..line_start - 1];
    let previous_start = previous.rfind('\n').map_or(0, |p| p + 1);
    previous[previous_start..].trim().is_empty()
}

/// 全文解析结果里空段落块的个数：连续插入后应为插入次数。
fn empty_blocks(app: &App) -> usize {
    app.preview
        .markdown
        .parsed
        .as_ref()
        .unwrap()
        .blocks
        .iter()
        .filter(|b| matches!(b, Block::Paragraph(i) if i.text.is_empty()))
        .count()
}

/// 找到正文文字恰为 `text` 的顶层段落块序号。空段落块文字为空，不会命中；
/// `parsed.blocks` 与 `laid.blocks` 一一对应，序号可直接用于 `Element::Block`。
fn block_with_text(app: &App, text: &str) -> usize {
    app.preview
        .markdown
        .parsed
        .as_ref()
        .unwrap()
        .blocks
        .iter()
        .position(|b| matches!(b, Block::Paragraph(i) if i.text == text))
        .unwrap_or_else(|| panic!("找不到段落 {text:?}"))
}

/// 光标是否停在最后一个空段落块的行首：把 `parsed` 里最后一个空段落块的起始字节与
/// 光标在原文中的位置比较。连续插入后光标应始终停在最后新增的那个空块上。
fn caret_on_last_empty_block(app: &App) -> bool {
    let parsed = app.preview.markdown.parsed.as_ref().unwrap();
    let last = parsed
        .blocks
        .iter()
        .zip(&parsed.ranges)
        .filter(|(b, _)| matches!(b, Block::Paragraph(i) if i.text.is_empty()))
        .map(|(_, r)| r.start)
        .next_back();
    last.is_some() && last == app.live_caret_source()
}

/// hover 到 `element` 的把手并点击 `side` 侧的插入按钮，等待解析、排版稳定。
/// 每次插入后 `drag.insert` 被清空、块序号变化，下一次必须重新定位、重新 hover。
fn insert_block(app: &mut App, element: Element, side: Side) {
    hover(app, element);
    let (x, y) = button(app, element, side);
    click(app, (x, y));
    settle(app);
}

/// 连续插入的公共断言：连点第 `i+1` 次后恰好 `i+1` 个空段落块、块数 `before + i + 1`、
/// 光标停在最后新增的空块、`with_caret()` 与 `expected[i]` 精确一致。
fn assert_consecutive(app: &mut App, before: usize, steps: &[(&str, Side)], expected: &[&str]) {
    for (i, (anchor, side)) in steps.iter().enumerate() {
        let block = block_with_text(app, anchor);
        insert_block(app, Element::Block(block), *side);
        let k = i + 1;
        assert_eq!(
            empty_blocks(app),
            k,
            "连插 {k} 次应有 {k} 个空块：{}",
            with_caret(app)
        );
        assert_eq!(
            app.preview.markdown.layout.as_ref().unwrap().blocks.len(),
            before + k,
            "连插 {k} 次块数应为 before+{k}：{}",
            with_caret(app)
        );
        assert!(
            caret_on_last_empty_block(app),
            "光标应停在最后新增的空块：{}",
            with_caret(app)
        );
        assert_eq!(with_caret(app), expected[i], "连插 {k} 次的光标文本");
    }
}

/// 在两个段落之间连续插入多个块：每点一次只多一个空块、空白区域不额外增长。覆盖 Above→Above、Below→Below、Above→Below、Below→Above 四种按法，
/// 连续插入 2 次 / 3 次都断言空块数、块数、精确源码与光标位置。
#[test]
fn consecutive_inserts_between_blocks_add_one_empty_block_each() {
    let expected = [
        "甲\n\n|\n\n乙\n",
        "甲\n\n\n|\n\n乙\n",
        "甲\n\n\n\n|\n\n乙\n",
    ];
    let styles: &[(&str, &[(&str, Side)])] = &[
        (
            "above-above",
            &[
                ("乙", Side::Above),
                ("乙", Side::Above),
                ("乙", Side::Above),
            ],
        ),
        (
            "below-below",
            &[
                ("甲", Side::Below),
                ("甲", Side::Below),
                ("甲", Side::Below),
            ],
        ),
        // 同一区域换边：先在「乙」上方插入，再在「甲」下方插入，仍落在甲乙之间。
        (
            "above-below",
            &[
                ("乙", Side::Above),
                ("甲", Side::Below),
                ("甲", Side::Below),
            ],
        ),
        (
            "below-above",
            &[
                ("甲", Side::Below),
                ("乙", Side::Above),
                ("乙", Side::Above),
            ],
        ),
    ];
    for (name, steps) in styles {
        let (mut app, dir) = insert_doc(&format!("md-consecutive-{name}"), "甲\n\n乙\n");
        let before = app.preview.markdown.layout.as_ref().unwrap().blocks.len();
        assert_consecutive(&mut app, before, steps, &expected);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// 文首连续插入：前导空行段按 `blank.rs` 的 `leading_blanks` 语义，每次也只多一个空块。
#[test]
fn consecutive_inserts_at_the_document_start() {
    let (mut app, dir) = insert_doc("md-consecutive-start", "甲\n\n乙\n");
    let before = app.preview.markdown.layout.as_ref().unwrap().blocks.len();
    let steps = [
        ("甲", Side::Above),
        ("甲", Side::Above),
        ("甲", Side::Above),
    ];
    let expected = [
        "|\n\n甲\n\n乙\n",
        "\n|\n\n甲\n\n乙\n",
        "\n\n|\n\n甲\n\n乙\n",
    ];
    assert_consecutive(&mut app, before, &steps, &expected);
    let _ = std::fs::remove_dir_all(&dir);
}

/// 文末连续插入：最后一个块的下方向尾随空行段插入，每次也只多一个空块。
#[test]
fn consecutive_inserts_at_the_document_end() {
    let (mut app, dir) = insert_doc("md-consecutive-end", "甲\n\n乙\n");
    let before = app.preview.markdown.layout.as_ref().unwrap().blocks.len();
    let steps = [
        ("乙", Side::Below),
        ("乙", Side::Below),
        ("乙", Side::Below),
    ];
    let expected = [
        "甲\n\n乙\n\n|\n",
        "甲\n\n乙\n\n\n|\n",
        "甲\n\n乙\n\n\n\n|\n",
    ];
    assert_consecutive(&mut app, before, &steps, &expected);
    let _ = std::fs::remove_dir_all(&dir);
}

/// CRLF 与中文正文下连续插入同样每次只多一个空块，且换行符、正文保持不变。
#[test]
fn consecutive_inserts_with_crlf_and_chinese() {
    let (mut app, dir) = insert_doc("md-consecutive-crlf", "甲\r\n\r\n乙\r\n");
    let before = app.preview.markdown.layout.as_ref().unwrap().blocks.len();
    let steps = [
        ("乙", Side::Above),
        ("乙", Side::Above),
        ("乙", Side::Above),
    ];
    let expected = [
        "甲\r\n\r\n|\r\n\r\n乙\r\n",
        "甲\r\n\r\n\r\n|\r\n\r\n乙\r\n",
        "甲\r\n\r\n\r\n\r\n|\r\n\r\n乙\r\n",
    ];
    assert_consecutive(&mut app, before, &steps, &expected);
    assert!(doc_text(&app).contains("\r\n"), "保留 CRLF 换行符");
    let _ = std::fs::remove_dir_all(&dir);

    let (mut app, dir) = insert_doc("md-consecutive-chinese", "中文一段\n\n中文二段\n");
    let before = app.preview.markdown.layout.as_ref().unwrap().blocks.len();
    let steps = [
        ("中文二段", Side::Above),
        ("中文二段", Side::Above),
        ("中文二段", Side::Above),
    ];
    let expected = [
        "中文一段\n\n|\n\n中文二段\n",
        "中文一段\n\n\n|\n\n中文二段\n",
        "中文一段\n\n\n\n|\n\n中文二段\n",
    ];
    assert_consecutive(&mut app, before, &steps, &expected);
    let _ = std::fs::remove_dir_all(&dir);
}

/// 连续插入两个空块后分别输入内容：不需要回车，多余空段落立即消失、排版恢复正常。
#[test]
fn typing_in_both_consecutive_blocks_normalizes_layout() {
    let (mut app, dir) = insert_doc("md-consecutive-then-type", "甲\n\n乙\n");
    let before = app.preview.markdown.layout.as_ref().unwrap().blocks.len();
    for _ in 0..2 {
        let block = block_with_text(&app, "乙");
        insert_block(&mut app, Element::Block(block), Side::Above);
    }
    assert_eq!(empty_blocks(&app), 2);
    assert_eq!(with_caret(&app), "甲\n\n\n|\n\n乙\n");

    // 在最后新增的空块里输入：不需回车，该块立即变成正文段落。规则统一后，甲与「测试」
    // 之间只剩连续两个空行，段长 2 的首尾都留作分隔、不再是可停光标的空段落，因此另一个
    // 空块也随之消失，全文只剩甲、测试、乙三个块。
    app.run(winc_editor::Command::Insert("测试".into()));
    settle(&mut app);
    assert_eq!(with_caret(&app), "甲\n\n\n测试|\n\n乙\n");
    assert_eq!(empty_blocks(&app), 0, "填好的空块不再是空段落");
    assert_eq!(
        app.preview.markdown.layout.as_ref().unwrap().blocks.len(),
        before + 1,
        "输入后只剩一个新块，没有多余空白行"
    );

    // 在剩下的空行处也输入：不需回车，两处内容相邻合为一个段落，全文没有多余空段落。
    put_caret(&mut app, "甲\n\n", true);
    app.run(winc_editor::Command::Insert("内容".into()));
    settle(&mut app);
    assert_eq!(with_caret(&app), "甲\n\n内容|\n测试\n\n乙\n");
    assert_eq!(empty_blocks(&app), 0, "全文不再有多余的空段落块");
    assert_eq!(
        app.preview.markdown.layout.as_ref().unwrap().blocks.len(),
        before + 1,
        "相邻两行内容在同一段落里，块数不含幽灵空块"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// 验证一次插入：光标落在空块、块数恰好加一、一次撤销恢复原文。
///
/// `blank.rs` 把连续空行段的首尾两行留作分隔，只有中间一行显示为空段落，因此插入块
/// 产生的三行空行只多出一个空块；「前后各一个空行」由
/// `block_insert_keeps_blank_lines_around_it` 用精确文本锁死。
fn assert_insert(app: &mut App, original: &str, added: usize) {
    settle(app);
    assert!(
        caret_on_empty_paragraph(app),
        "光标应落在新空块：{}",
        with_caret(app)
    );
    let expected = app.preview.markdown.layout.as_ref().unwrap().blocks.len();
    assert_eq!(expected, added, "插入后应恰好多一个块：{expected}");
    app.run(winc_editor::Command::Undo);
    settle(app);
    assert_eq!(doc_text(app), original);
}

/// 返回文首列表的项数。
fn list_item_count(app: &App) -> usize {
    match app
        .preview
        .markdown
        .parsed
        .as_ref()
        .unwrap()
        .blocks
        .first()
        .unwrap()
    {
        Block::List(_, items) => items.len(),
        other => panic!("文首应是列表：{other:?}"),
    }
}

/// 验证一次列表项插入：光标落在新项、项数加一、一次撤销恢复原文。
fn assert_item_insert(text: &str, name: &str, item: usize, side: Side, expected: &str) {
    let (mut app, dir) = insert_doc(name, text);
    let before = list_item_count(&app);
    let element = Element::Item { block: 0, item };
    hover(&mut app, element);
    let (x, y) = button(&app, element, side);
    click(&mut app, (x, y));
    settle(&mut app);
    assert_eq!(with_caret(&app), expected, "光标应落在新空列表项");
    assert_eq!(list_item_count(&app), before + 1, "列表项应多一项");
    app.run(winc_editor::Command::Undo);
    settle(&mut app);
    assert_eq!(doc_text(&app), text, "一次撤销恢复原文");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn insert_buttons_hide_over_body_text() {
    let (mut app, dir) = insert_doc("md-insert-hide", "甲\n\n乙\n");
    let (x, y) = body(&app, 0);
    app.on_mouse_move(x, y);
    paint(&mut app);
    assert!(app.preview.markdown.drag.insert.is_none());
    assert!(app.hits.markdown_insert.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn insert_buttons_appear_on_the_handle() {
    let (mut app, dir) = insert_doc("md-insert-show", "甲\n\n乙\n");
    hover(&mut app, Element::Block(1));
    let buttons = app
        .preview
        .markdown
        .drag
        .insert
        .as_ref()
        .expect("把手上显示插入按钮");
    assert_eq!(buttons.element, Element::Block(1));
    assert!(buttons.over.is_none());
    let (above, below) = app.hits.markdown_insert.expect("登记命中矩形");
    assert!(above.y < below.y, "{above:?} {below:?}");
    let grip = app
        .preview
        .markdown
        .handle_rect(&app, Element::Block(1))
        .unwrap();
    assert!(above.bottom() <= grip.y, "{above:?} {grip:?}");
    assert!(below.y >= grip.bottom(), "{below:?} {grip:?}");
    for side in [Side::Above, Side::Below] {
        let (x, y) = button(&app, Element::Block(1), side);
        app.on_mouse_move(x, y);
        assert_eq!(app.hover_at(x, y), Hover::MarkdownInsert(side));
        assert!(app.hover_at(x, y).has_tooltip());
        assert_eq!(app.pointer.cursor_icon, winit::window::CursorIcon::Pointer);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn insert_buttons_pin_the_element_when_the_pointer_moves_over_them() {
    let (mut app, dir) = insert_doc("md-insert-pin", "甲\n\n乙\n\n丙\n");
    hover(&mut app, Element::Block(1));
    assert_eq!(
        app.preview.markdown.drag.insert.as_ref().unwrap().element,
        Element::Block(1)
    );
    // 上方按钮的纵坐标已经越过第 1 块的上边缘：仍必须钉住原块。
    let (ax, ay) = button(&app, Element::Block(1), Side::Above);
    app.on_mouse_move(ax, ay);
    paint(&mut app);
    assert_eq!(
        app.preview.markdown.drag.insert.as_ref().unwrap().element,
        Element::Block(1),
        "按钮组显示期间应钉住原块"
    );
    assert_eq!(app.hover_at(ax, ay), Hover::MarkdownInsert(Side::Above));
    let (bx, by) = button(&app, Element::Block(1), Side::Below);
    app.on_mouse_move(bx, by);
    paint(&mut app);
    assert_eq!(
        app.preview.markdown.drag.insert.as_ref().unwrap().element,
        Element::Block(1),
        "换到另一侧仍应钉住原块"
    );
    assert_eq!(app.hover_at(bx, by), Hover::MarkdownInsert(Side::Below));
    // 离开按钮组后回到常规逻辑。
    app.on_mouse_move(app.layout.tree.x + 10.0, 400.0);
    paint(&mut app);
    assert!(app.preview.markdown.drag.insert.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_handle_stays_on_the_pinned_block_near_the_insert_buttons() {
    let (mut app, dir) = insert_doc("md-insert-pinned-handle", "甲\n\n乙\n\n丙\n");
    hover(&mut app, Element::Block(1));
    let (hx, hy) = handle(&app, Element::Block(1));
    let (ax, ay) = button(&app, Element::Block(1), Side::Above);
    app.on_mouse_move(ax, ay);
    paint(&mut app);
    // 上方按钮的纵坐标已越过第 1 块的上边缘；把手的绘制与命中都必须用钉住的单元。
    assert_eq!(
        app.preview.markdown.handle_element(&app, ax, ay),
        Some(Element::Block(1))
    );
    assert_eq!(app.markdown_handle_at(hx, hy), Some(Element::Block(1)));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn clicking_above_inserts_an_empty_block() {
    let (mut app, dir) = insert_doc("md-insert-above", "甲\n\n乙\n");
    let before = app.preview.markdown.layout.as_ref().unwrap().blocks.len();
    hover(&mut app, Element::Block(1));
    let (x, y) = button(&app, Element::Block(1), Side::Above);
    click(&mut app, (x, y));
    assert!(app.preview.markdown.drag.insert.is_none());
    assert!(app.preview.markdown.drag.hover.is_none());
    assert_insert(&mut app, "甲\n\n乙\n", before + 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn clicking_below_inserts_an_empty_block() {
    let (mut app, dir) = insert_doc("md-insert-below", "甲\n\n乙\n");
    let before = app.preview.markdown.layout.as_ref().unwrap().blocks.len();
    hover(&mut app, Element::Block(0));
    let (x, y) = button(&app, Element::Block(0), Side::Below);
    click(&mut app, (x, y));
    assert!(app.preview.markdown.drag.insert.is_none());
    assert_insert(&mut app, "甲\n\n乙\n", before + 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn list_items_have_insert_buttons() {
    let (mut app, dir) = insert_doc("md-insert-list", "- 甲\n- 乙\n- 丙\n");
    let element = Element::Item { block: 0, item: 1 };
    hover(&mut app, element);
    let buttons = app
        .preview
        .markdown
        .drag
        .insert
        .as_ref()
        .expect("列表项把手上显示插入按钮");
    assert_eq!(buttons.element, element, "列表项同样钉住");
    assert!(app.hits.markdown_insert.is_some());
    for side in [Side::Above, Side::Below] {
        let (x, y) = button(&app, element, side);
        app.on_mouse_move(x, y);
        assert_eq!(app.hover_at(x, y), Hover::MarkdownInsert(side));
        assert!(app.hover_at(x, y).has_tooltip());
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn clicking_above_a_list_item_inserts_an_empty_item() {
    assert_item_insert(
        "- 甲\n- 乙\n- 丙\n",
        "md-insert-item-above",
        1,
        Side::Above,
        "- 甲\n- |\n- 乙\n- 丙\n",
    );
}

#[test]
fn clicking_below_a_list_item_inserts_an_empty_item() {
    assert_item_insert(
        "- 甲\n- 乙\n- 丙\n",
        "md-insert-item-below",
        1,
        Side::Below,
        "- 甲\n- 乙\n- |\n- 丙\n",
    );
}

#[test]
fn list_item_insert_buttons_pin_the_element() {
    let (mut app, dir) = insert_doc("md-insert-item-pin", "- 甲\n- 乙\n- 丙\n");
    let element = Element::Item { block: 0, item: 1 };
    hover(&mut app, element);
    let (hx, hy) = handle(&app, element);
    let (ax, ay) = button(&app, element, Side::Above);
    app.on_mouse_move(ax, ay);
    paint(&mut app);
    // 上方按钮越过该项上边缘，仍必须钉住原列表项。
    assert_eq!(
        app.preview.markdown.handle_element(&app, ax, ay),
        Some(element)
    );
    assert_eq!(app.markdown_handle_at(hx, hy), Some(element));
    assert_eq!(app.hover_at(ax, ay), Hover::MarkdownInsert(Side::Above));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn inserting_a_task_item_keeps_an_unchecked_box() {
    let (mut app, dir) = insert_doc("md-insert-item-task", "- [ ] 甲\n- [x] 乙\n");
    let element = Element::Item { block: 0, item: 1 };
    hover(&mut app, element);
    let (x, y) = button(&app, element, Side::Above);
    click(&mut app, (x, y));
    settle(&mut app);
    assert_eq!(with_caret(&app), "- [ ] 甲\n- [ ] |\n- [x] 乙\n");
    let Block::List(_, items) = app
        .preview
        .markdown
        .parsed
        .as_ref()
        .unwrap()
        .blocks
        .first()
        .unwrap()
    else {
        panic!("文首应是任务列表");
    };
    assert_eq!(items[1].task, Some(false), "新项仍是任务项且未勾选");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn inserting_an_item_keeps_the_indentation() {
    assert_item_insert(
        "  - 甲\n  - 乙\n",
        "md-insert-item-indent",
        0,
        Side::Above,
        "  - |\n  - 甲\n  - 乙\n",
    );
}

#[test]
fn inserting_an_ordered_item_reuses_the_number_prefix() {
    // 插入时复制当前项的编号前缀；可编辑预览的既有实时重编号随即把新项修正为下一个编号。
    // 已知行为：若没有实时重编号（如纯源码路径），非 uniform 列表（1./2.）会留下重复数字，
    // 但 CommonMark 的显示编号由首项决定并递增，渲染仍连续；本轮不做整体重编号（P1 可选增强）。
    assert_item_insert(
        "1. 甲\n2. 乙\n",
        "md-insert-item-ordered",
        1,
        Side::Below,
        "1. 甲\n2. 乙\n3. |\n",
    );
}

#[test]
fn inserting_below_the_last_item_of_a_two_item_list() {
    assert_item_insert(
        "- 甲\n- 乙\n",
        "md-insert-item-last",
        1,
        Side::Below,
        "- 甲\n- 乙\n- |\n",
    );
}

#[test]
fn inserting_an_item_with_crlf_keeps_line_endings() {
    assert_item_insert(
        "- 甲\r\n- 乙\r\n",
        "md-insert-item-crlf",
        1,
        Side::Above,
        "- 甲\r\n- |\r\n- 乙\r\n",
    );
}

#[test]
fn inserting_items_with_each_bullet_marker_and_chinese_text() {
    for marker in ["-", "*", "+"] {
        let text = format!("{marker} 中文甲\n{marker} 中文乙\n");
        let expected = format!("{marker} |\n{marker} 中文甲\n{marker} 中文乙\n");
        assert_item_insert(
            &text,
            &format!("md-insert-item-bullet-{marker}"),
            0,
            Side::Above,
            &expected,
        );
    }
}

#[test]
fn list_item_insert_buttons_respect_readonly_drag_and_setting() {
    // 只读：把手与按钮都不显示，按原按钮位置点击也不改文档。
    let (mut app, dir) = insert_doc("md-insert-item-readonly", "- 甲\n- 乙\n");
    app.editor.active_mut().unwrap().readonly = true;
    settle(&mut app);
    let (x, y) = body(&app, 0);
    app.on_mouse_move(x, y);
    paint(&mut app);
    assert!(app.preview.markdown.drag.insert.is_none());
    assert!(app.hits.markdown_insert.is_none());
    let _ = std::fs::remove_dir_all(&dir);

    // 拖动中：按钮组清空，即使指针落在原按钮位置也不能误触插入。
    let (mut app, dir) = insert_doc("md-insert-item-dragging", "- 甲\n- 乙\n- 丙\n");
    let element = Element::Item { block: 0, item: 1 };
    hover(&mut app, element);
    app.on_mouse_down(MouseButton::Left);
    paint(&mut app);
    assert!(app.preview.markdown.drag.insert.is_none());
    let original = doc_text(&app);
    app.on_mouse_up(MouseButton::Right);
    assert_eq!(doc_text(&app), original);
    let _ = std::fs::remove_dir_all(&dir);

    // 设置关闭：列表项同样不显示按钮。
    let (mut app, dir) = insert_doc("md-insert-item-setting", "- 甲\n- 乙\n");
    hover(&mut app, Element::Item { block: 0, item: 1 });
    assert!(app.preview.markdown.drag.insert.is_some());
    app.config.markdown_drag = Some(false);
    settle(&mut app);
    app.on_mouse_move(app.layout.tree.x + 10.0, 400.0);
    paint(&mut app);
    let (x, y) = body(&app, 0);
    app.on_mouse_move(x, y);
    paint(&mut app);
    assert!(app.preview.markdown.drag.insert.is_none());
    assert!(app.hits.markdown_insert.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn no_insert_buttons_during_a_drag() {
    let (mut app, dir) = insert_doc("md-insert-dragging", "甲\n\n乙\n\n丙\n");
    hover(&mut app, Element::Block(0));
    app.on_mouse_down(MouseButton::Left);
    paint(&mut app);
    assert!(
        app.preview.markdown.drag.insert.is_none(),
        "拖动中不显示插入按钮"
    );
    // 拖动中即使指针落在原按钮位置，也不能误触插入。
    let original = doc_text(&app);
    app.on_mouse_up(MouseButton::Right);
    assert_eq!(doc_text(&app), original);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_readonly_document_has_no_insert_buttons() {
    let (mut app, dir) = insert_doc("md-insert-readonly", "甲\n\n乙\n");
    app.editor.active_mut().unwrap().readonly = true;
    settle(&mut app);
    let (x, y) = body(&app, 0);
    app.on_mouse_move(x, y);
    paint(&mut app);
    assert!(app.preview.markdown.drag.insert.is_none());
    assert!(app.hits.markdown_insert.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn insert_buttons_respect_the_setting() {
    let (mut app, dir) = insert_doc("md-insert-setting", "甲\n\n乙\n");
    hover(&mut app, Element::Block(0));
    assert!(app.preview.markdown.drag.insert.is_some());
    app.config.markdown_drag = Some(false);
    settle(&mut app);
    app.on_mouse_move(app.layout.tree.x + 10.0, 400.0);
    paint(&mut app);
    let (x, y) = body(&app, 0);
    app.on_mouse_move(x, y);
    paint(&mut app);
    assert!(app.preview.markdown.drag.insert.is_none());
    assert!(app.hits.markdown_insert.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn inserting_at_the_document_boundaries_and_with_utf8() {
    // 四个边界用例插入后都只多出一个空块，块数恰好 +1：文首的两个前导空行按 `blank.rs`
    // 的文首规则只留一个空段落，其余情形的三行连续空行按块间规则只留中间一行（首尾行留作
    // 分隔）。精确断言不加宽。
    for (name, text, block, side) in [
        ("md-insert-doc-start", "甲\n\n乙\n", 0, Side::Above),
        ("md-insert-doc-end", "甲\n\n乙\n", 1, Side::Below),
        (
            "md-insert-chinese",
            "中文一段\n\n中文二段\n",
            1,
            Side::Above,
        ),
        ("md-insert-tight", "# 标题\n正文\n\n后文\n", 1, Side::Below),
    ] {
        let (mut app, dir) = insert_doc(name, text);
        let before = app.preview.markdown.layout.as_ref().unwrap().blocks.len();
        hover(&mut app, Element::Block(block));
        let (x, y) = button(&app, Element::Block(block), side);
        click(&mut app, (x, y));
        assert_insert(&mut app, text, before + 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn inserting_with_crlf_keeps_line_endings() {
    let text = "甲\r\n\r\n乙\r\n";
    let (mut app, dir) = insert_doc("md-insert-crlf", text);
    let before = app.preview.markdown.layout.as_ref().unwrap().blocks.len();
    hover(&mut app, Element::Block(1));
    let (x, y) = button(&app, Element::Block(1), Side::Above);
    click(&mut app, (x, y));
    settle(&mut app);
    assert!(caret_on_empty_paragraph(&app), "{}", with_caret(&app));
    assert!(doc_text(&app).contains("\r\n"), "保留 CRLF");
    assert_eq!(
        app.preview.markdown.layout.as_ref().unwrap().blocks.len(),
        before + 1,
        "插入后恰好多一个块"
    );
    app.run(winc_editor::Command::Undo);
    settle(&mut app);
    assert_eq!(doc_text(&app), text);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn front_matter_has_no_insert_buttons() {
    let (mut app, dir) = insert_doc("md-insert-front-matter", "---\ntitle: 测试\n---\n\n正文\n");
    assert!(
        app.preview
            .markdown
            .handle_rect(&app, Element::Block(0))
            .is_none(),
        "front matter 不可拖动"
    );
    hover(&mut app, Element::Block(1));
    assert!(app.preview.markdown.drag.insert.is_some());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn insert_button_animation_is_fixed_in_tests() {
    let (mut app, dir) = insert_doc("md-insert-animation", "甲\n\n乙\n");
    app.preview.markdown.frozen = Some(std::time::Duration::ZERO);
    hover(&mut app, Element::Block(1));
    assert!(app.animating(), "淡入尚未结束");
    assert!(
        app.preview
            .markdown
            .drag
            .insert
            .as_ref()
            .unwrap()
            .fade
            .is_some()
    );

    // 测试时钟固定在创建时的时间，直接把淡入时钟推进到终点，验证收敛逻辑。
    if let Some(buttons) = app.preview.markdown.drag.insert.as_mut() {
        buttons.fade = Some(crate::app::animation::Clock::frozen(
            std::time::Duration::from_millis(140),
            std::time::Duration::from_millis(140),
        ));
    }
    app.settle_animations();
    paint(&mut app);
    paint(&mut app);
    assert!(!app.animating(), "动画结束后不再请求重绘");
    let buttons = app.preview.markdown.drag.insert.as_ref().unwrap();
    assert!(buttons.fade.is_none(), "淡入时钟收敛到终态");
    let _ = std::fs::remove_dir_all(&dir);
}

/// 审核补测：松散列表（项间有空行）里，插入点落在分隔空行之后时新项仍属于同一个列表。
#[test]
fn a_loose_list_keeps_the_new_item_in_the_same_list() {
    let text = "- 甲\n\n- 乙\n";
    // 「下方」插在当前项正文之后、「上方」插在目标项之前，松散列表里两者落在分隔空行的两侧。
    for (item, side, expected) in [
        (0, Side::Below, "- 甲\n- |\n\n- 乙\n"),
        (1, Side::Above, "- 甲\n\n- |\n- 乙\n"),
    ] {
        let (mut app, dir) = insert_doc(&format!("md-insert-loose-{item}-{side:?}"), text);
        let before = list_item_count(&app);
        let blocks = app.preview.markdown.parsed.as_ref().unwrap().blocks.len();
        let element = Element::Item { block: 0, item };
        hover(&mut app, element);
        let (x, y) = button(&app, element, side);
        click(&mut app, (x, y));
        settle(&mut app);
        assert_eq!(with_caret(&app), expected, "光标应落在新空列表项");
        assert_eq!(list_item_count(&app), before + 1, "松散列表项数加一");
        assert_eq!(
            app.preview.markdown.parsed.as_ref().unwrap().blocks.len(),
            blocks,
            "新项不能把列表拆成两个块"
        );
        app.run(winc_editor::Command::Undo);
        settle(&mut app);
        assert_eq!(doc_text(&app), text);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// 审核补测：列表后面接空行和段落时，末项的「下方插入」不能让新项跑到分隔空行之后，
/// 否则新项会另起一个列表并把后面的段落当成懒续行吞进去。
#[test]
fn inserting_below_the_last_item_keeps_the_following_paragraph_separate() {
    let text = "- 甲\n- 乙\n\n丙\n";
    let (mut app, dir) = insert_doc("md-insert-list-then-paragraph", text);
    let before = list_item_count(&app);
    let blocks = app.preview.markdown.parsed.as_ref().unwrap().blocks.len();
    let element = Element::Item { block: 0, item: 1 };
    hover(&mut app, element);
    let (x, y) = button(&app, element, Side::Below);
    click(&mut app, (x, y));
    settle(&mut app);
    assert_eq!(
        with_caret(&app),
        "- 甲\n- 乙\n- |\n\n丙\n",
        "新项应紧跟列表末行，后面的段落仍由空行分隔"
    );
    assert_eq!(list_item_count(&app), before + 1, "新项仍属同一列表");
    assert_eq!(
        app.preview.markdown.parsed.as_ref().unwrap().blocks.len(),
        blocks,
        "列表不能被拆分，后面的段落也不能被吞进列表项"
    );
    app.run(winc_editor::Command::Undo);
    settle(&mut app);
    assert_eq!(doc_text(&app), text);
    let _ = std::fs::remove_dir_all(&dir);
}

/// 顶层块插入的块前后各留一个空行：它是独立段落，在新块里打字不会和前后块合并。
#[test]
fn block_insert_keeps_blank_lines_around_it() {
    for (name, block, side) in [
        ("md-insert-blanks-above", 1, Side::Above),
        ("md-insert-blanks-below", 0, Side::Below),
    ] {
        let (mut app, dir) = insert_doc(name, "甲\n\n乙\n");
        hover(&mut app, Element::Block(block));
        let (x, y) = button(&app, Element::Block(block), side);
        click(&mut app, (x, y));
        settle(&mut app);
        assert_eq!(
            with_caret(&app),
            "甲\n\n|\n\n乙\n",
            "新块前后各有一个空行，光标落在中间的空块"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// 回归（用户录屏反馈）：插入块后在新块里输入内容，多余的空白行立即消失，无需回车。
#[test]
fn typing_in_the_new_block_removes_the_extra_blank_line_immediately() {
    let (mut app, dir) = insert_doc("md-insert-then-type", "甲\n\n乙\n");
    let before = app.preview.markdown.layout.as_ref().unwrap().blocks.len();
    hover(&mut app, Element::Block(1));
    let (x, y) = button(&app, Element::Block(1), Side::Above);
    click(&mut app, (x, y));
    settle(&mut app);
    // 三行连续空行只产生一个空段落：插入后恰好多一个块，没有多余空白行。
    assert_eq!(with_caret(&app), "甲\n\n|\n\n乙\n");
    assert_eq!(
        app.preview.markdown.layout.as_ref().unwrap().blocks.len(),
        before + 1
    );
    // 在新块里输入内容：不需要回车，多余空段落立即消失。
    app.run(winc_editor::Command::Insert("测试".into()));
    settle(&mut app);
    assert_eq!(with_caret(&app), "甲\n\n测试|\n\n乙\n");
    let empty = app
        .preview
        .markdown
        .parsed
        .as_ref()
        .unwrap()
        .blocks
        .iter()
        .filter(|b| matches!(b, Block::Paragraph(i) if i.text.is_empty()))
        .count();
    assert_eq!(empty, 0, "全文解析里不应再有多余的空段落");
    assert_eq!(
        app.preview.markdown.layout.as_ref().unwrap().blocks.len(),
        before + 1,
        "输入后仍只有一个新块，不多出空白行"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// 文首插入：新块是文档最前面的独立段落，光标停在文首的空块；在新块里输入内容后多余的
/// 空段落立即消失，不需要回车（用户录屏反馈在文首的回归）。
#[test]
fn typing_at_the_document_start_removes_the_extra_blank_line_immediately() {
    let (mut app, dir) = insert_doc("md-insert-doc-start-then-type", "甲\n\n乙\n");
    let before = app.preview.markdown.layout.as_ref().unwrap().blocks.len();
    hover(&mut app, Element::Block(0));
    let (x, y) = button(&app, Element::Block(0), Side::Above);
    click(&mut app, (x, y));
    settle(&mut app);
    // 文首两个前导空行只显示一个空段落（`blank.rs` 的文首规则）：源码是 `|\n\n甲\n\n乙\n`，
    // 光标在文档最开头的空块，块数恰好 +1，光标下面不再有多余空白行。
    assert_eq!(with_caret(&app), "|\n\n甲\n\n乙\n");
    assert_eq!(
        app.preview.markdown.layout.as_ref().unwrap().blocks.len(),
        before + 1,
        "文首插入后恰好多一个块"
    );
    // 在新块里输入内容：不需要回车，多余空段落立即消失。
    app.run(winc_editor::Command::Insert("测试".into()));
    settle(&mut app);
    assert_eq!(with_caret(&app), "测试|\n\n甲\n\n乙\n");
    let empty = app
        .preview
        .markdown
        .parsed
        .as_ref()
        .unwrap()
        .blocks
        .iter()
        .filter(|b| matches!(b, Block::Paragraph(i) if i.text.is_empty()))
        .count();
    assert_eq!(empty, 0, "全文解析里不应再有多余的空段落");
    assert_eq!(
        app.preview.markdown.layout.as_ref().unwrap().blocks.len(),
        before + 1,
        "输入后仍只有一个新块，不多出空白行"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// 连插两个空块后逐次退格：第一次就少一个空块、第二次就归零，
/// 不需要第三次。规则统一后块间段长 2 不再生成可停光标的空段落，段长 4→3→2 依次对应
/// 空块 2→1→0，每次退格都有可见反馈。
///
/// 连插后光标在最后新增的空块，第一次退格删掉它后光标落在剩下的（原来的第一个）空块上，
/// 第二次退格再删掉它 —— 「最后空块」「第一个空块」两种光标起点都在这一条连续退格里覆盖。
/// LF 与中文正文各测一次，`with_caret()`、`empty_blocks`、`laid.blocks.len()` 都精确断言。
#[test]
fn backspace_after_two_consecutive_inserts_removes_one_block_each_time() {
    for (name, text, anchor, expected) in [
        (
            "lf",
            "甲\n\n乙\n",
            "乙",
            vec![
                ("甲\n\n\n|\n\n乙\n".to_string(), 2isize, 2isize),
                ("甲\n\n|\n\n乙\n".to_string(), 1, 1),
                ("甲|\n\n\n乙\n".to_string(), 0, 0),
            ],
        ),
        (
            "chinese",
            "中文一段\n\n中文二段\n",
            "中文二段",
            vec![
                ("中文一段\n\n\n|\n\n中文二段\n".to_string(), 2, 2),
                ("中文一段\n\n|\n\n中文二段\n".to_string(), 1, 1),
                ("中文一段|\n\n\n中文二段\n".to_string(), 0, 0),
            ],
        ),
    ] {
        let (mut app, dir) = insert_doc(&format!("md-backspace-{name}"), text);
        let before = app.preview.markdown.layout.as_ref().unwrap().blocks.len();
        for _ in 0..2 {
            let block = block_with_text(&app, anchor);
            insert_block(&mut app, Element::Block(block), Side::Above);
        }
        // 三元组依次是精确源码、empty_blocks、块数相对 before 的增量。
        let snap = |app: &App| {
            (
                with_caret(app),
                empty_blocks(app) as isize,
                app.preview.markdown.layout.as_ref().unwrap().blocks.len() as isize
                    - before as isize,
            )
        };
        assert!(
            caret_on_last_empty_block(&app),
            "{name} 连插后光标应在最后新增的空块：{}",
            with_caret(&app)
        );
        let mut states = vec![snap(&app)];
        for _ in 0..2 {
            press(&mut app, NamedKey::Backspace, false);
            // 第一次退格后光标移到剩下的（第一个）空块，第二次退格从这里删掉它。
            if states.len() == 1 {
                assert!(
                    caret_on_last_empty_block(&app),
                    "{name} 第一次退格后光标应在剩下的空块：{}",
                    with_caret(&app)
                );
            }
            states.push(snap(&app));
        }
        // 依次为 2→1→0 个空块、块数 +2→+1→+0；两次即归零，不需要第三次退格。
        assert_eq!(states, expected, "{name} 退格逐次状态");
        assert_eq!(empty_blocks(&app), 0, "{name} 两次退格后应清零");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// 补充覆盖：把光标手动移到第一个空块后开始退格，两次内也能把两个空块清空。
/// `live_backspace` 在光标位于第一个空块（其上一行是段首分隔、不是空块）时会把光标合并到
/// 上一块末尾，因此每次退格前把光标重新放回当前空块；核心断言仍是「段长 2 不再生成空段落、
/// 第一次退格少一个空块、第二次归零」。
#[test]
fn backspace_starting_at_the_first_empty_block_also_clears_both() {
    let (mut app, dir) = insert_doc("md-backspace-first", "甲\n\n乙\n");
    let before = app.preview.markdown.layout.as_ref().unwrap().blocks.len();
    for _ in 0..2 {
        let block = block_with_text(&app, "乙");
        insert_block(&mut app, Element::Block(block), Side::Above);
    }
    assert_eq!(
        empty_blocks(&app),
        2,
        "连插两次应有两个空块：{}",
        with_caret(&app)
    );
    // 连插后的默认位置是最后那个空块；手动移到第一个空块。
    put_caret(&mut app, "甲\n\n", true);
    assert_eq!(with_caret(&app), "甲\n\n|\n\n\n乙\n");
    press(&mut app, NamedKey::Backspace, false);
    assert_eq!(
        empty_blocks(&app),
        1,
        "第一次退格应少一个空块：{}",
        with_caret(&app)
    );
    assert_eq!(with_caret(&app), "甲|\n\n\n\n乙\n");
    // 第一次退格把光标合并到「甲」末尾；放回剩下的那个空块再退格一次即归零。
    put_caret(&mut app, "甲\n\n", true);
    press(&mut app, NamedKey::Backspace, false);
    assert_eq!(
        empty_blocks(&app),
        0,
        "第二次退格应清零：{}",
        with_caret(&app)
    );
    assert_eq!(with_caret(&app), "甲|\n\n\n乙\n");
    assert_eq!(
        app.preview.markdown.layout.as_ref().unwrap().blocks.len(),
        before,
        "两次退格后块数回到原值"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// 补充覆盖：CRLF 文档连插两个空块仍是 2 个空块（§17 不回归），第一次退格少一个空块
/// （1 个），源码与块数精确。`live_backspace` 在 CRLF 下「只去掉一个空行」每次只删 `\r\n`
/// 的一个字符（`\r`），后续退格不按段长逐次减 1，因此这里锁死连插块数与第一次退格的反馈；
/// 「段长 2 不再生成空段落、两次退格归零」由上面的 LF 测试精确锁死。
#[test]
fn crlf_consecutive_inserts_and_first_backspace_keep_block_counts() {
    let (mut app, dir) = insert_doc("md-backspace-crlf", "甲\r\n\r\n乙\r\n");
    let before = app.preview.markdown.layout.as_ref().unwrap().blocks.len();
    for _ in 0..2 {
        let block = block_with_text(&app, "乙");
        insert_block(&mut app, Element::Block(block), Side::Above);
    }
    assert_eq!(
        empty_blocks(&app),
        2,
        "连插两次应有两个空块：{}",
        with_caret(&app)
    );
    assert_eq!(with_caret(&app), "甲\r\n\r\n\r\n|\r\n\r\n乙\r\n");
    assert_eq!(
        app.preview.markdown.layout.as_ref().unwrap().blocks.len(),
        before + 2
    );
    press(&mut app, NamedKey::Backspace, false);
    assert_eq!(
        empty_blocks(&app),
        1,
        "第一次退格应少一个空块：{}",
        with_caret(&app)
    );
    assert_eq!(with_caret(&app), "甲\r\n\r\n|\r\n\r\n乙\r\n");
    assert_eq!(
        app.preview.markdown.layout.as_ref().unwrap().blocks.len(),
        before + 1
    );
    assert!(doc_text(&app).contains("\r\n"), "保留 CRLF 换行符");
    let _ = std::fs::remove_dir_all(&dir);
}
