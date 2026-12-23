//! Convert common assistant Markdown to the subset of HTML accepted by Telegram.
//! Never pass user-provided tags through. Unrecognized constructs remain text.
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn inline(mut s: &str) -> String {
    let mut out = String::new();
    'next: while !s.is_empty() {
        if let Some(rest) = s.strip_prefix('[') {
            if let Some((label, tail)) = rest.split_once("](") {
                if let Some((url, after)) = tail.split_once(')') {
                    if !label.is_empty()
                        && !label.contains('[')
                        && (url.starts_with("https://") || url.starts_with("http://"))
                        && !url.contains(['"', '\'', '<', '>'])
                        && !url.chars().any(|c| c.is_whitespace() || c.is_control())
                    {
                        out.push_str(&format!(
                            "<a href=\"{}\">{}</a>",
                            escape(url),
                            escape(label)
                        ));
                        s = after;
                        continue;
                    }
                }
            }
        }
        for (token, tag) in [("`", "code"), ("**", "b"), ("~~", "s"), ("*", "i")] {
            if let Some(rest) = s.strip_prefix(token) {
                if let Some((content, after)) = rest.split_once(token) {
                    if !content.is_empty() && (token == "`" || content.trim() == content) {
                        out.push_str(&format!("<{tag}>{}</{tag}>", escape(content)));
                        s = after;
                        continue 'next;
                    }
                }
            }
        }
        let ch = s.chars().next().expect("nonempty remainder");
        match ch {
            '"' => out.push_str("&quot;"),
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
        s = &s[ch.len_utf8()..];
    }
    out
}

pub(crate) fn render(text: &str) -> String {
    let mut lines = text.split('\n').peekable();
    let mut blocks = Vec::new();
    while let Some(line) = lines.next() {
        if let Some(lang) = line.strip_prefix("```") {
            if let Some(one) = lang.strip_suffix("```") {
                blocks.push(format!("<pre>{}</pre>", escape(one)));
                continue;
            }
            if lang.contains('`') {
                blocks.push(escape(line));
                continue;
            }
            let mut body = String::new();
            for part in lines.by_ref() {
                if part.trim() == "```" {
                    break;
                }
                body.push_str(part);
                body.push('\n');
            }
            if body.is_empty() {
                blocks.push(escape(line));
                continue;
            }
            let class = if !lang.is_empty()
                && lang.len() <= 32
                && lang
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_+-".contains(&b))
            {
                format!(" class=\"language-{lang}\"")
            } else {
                String::new()
            };
            blocks.push(format!("<pre><code{class}>{}</code></pre>", escape(&body)));
        } else if line.trim_start().starts_with('|')
            && lines
                .peek()
                .is_some_and(|l| l.contains("---") && l.contains('|'))
        {
            let mut table = line.to_owned();
            while let Some(row) = lines.next_if(|l| l.trim_start().starts_with('|')) {
                table.push('\n');
                table.push_str(row);
            }
            blocks.push(format!("<pre>{}</pre>", escape(&table)));
        } else if let Some(quote) = line.strip_prefix("> ") {
            blocks.push(format!("<blockquote>{}</blockquote>", inline(quote)));
        } else if let Some(title) = line
            .trim_start_matches('#')
            .strip_prefix(' ')
            .filter(|_| line.starts_with('#'))
        {
            blocks.push(format!("<b>{}</b>", escape(title.trim_matches('*'))));
        } else if let Some(item) = line.strip_prefix("- ") {
            blocks.push(format!("• {}", inline(item)));
        } else {
            blocks.push(inline(line));
        }
    }
    blocks.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chinese_dm() {
        assert_eq!(render("### 标题\n**粗体** *斜体* ~~删除~~ `code`\n> 引用\n[文档](https://example.org)"), "<b>标题</b>\n<b>粗体</b> <i>斜体</i> <s>删除</s> <code>code</code>\n<blockquote>引用</blockquote>\n<a href=\"https://example.org\">文档</a>");
    }
    #[test]
    fn one_line_fence() {
        assert_eq!(
            render("```hello```\n**world**"),
            "<pre>hello</pre>\n<b>world</b>"
        );
    }
    #[test]
    fn code_is_literal() {
        assert_eq!(
            render("```python\nprint('**hi** < &')\n```"),
            "<pre><code class=\"language-python\">print('**hi** &lt; &amp;')\n</code></pre>"
        );
    }
    #[test]
    fn no_markup_injection() {
        assert_eq!(
            render("<b>A&B</b> [x](javascript:foo) a_b_c *unfinished"),
            "&lt;b&gt;A&amp;B&lt;/b&gt; [x](javascript:foo) a_b_c *unfinished"
        );
        assert!(!render("[x](https://example.org/\"onclick=1)").contains("\"onclick"));
    }
    #[test]
    fn table_as_one_block() {
        assert_eq!(
            render("| a | b |\n|---|---|\n| A | B |"),
            "<pre>| a | b |\n|---|---|\n| A | B |</pre>"
        );
    }
}
