use crate::api::SearchHit;
use console::Style;

pub fn print_page(content: &str) {
    let heading_style = Style::new().yellow().bold();
    let dim_style = Style::new().dim();

    let term_width = console::Term::stdout()
        .size_checked()
        .map(|(_, w)| w as usize)
        .unwrap_or(80);

    for line in content.lines() {
        if line.starts_with('#') {
            println!("{}", heading_style.apply_to(line));
        } else if line.starts_with('>') {
            println!("{}", dim_style.apply_to(line));
        } else if line.starts_with("---") {
            println!("{}", dim_style.apply_to("─".repeat(term_width.min(60))));
        } else {
            println!("{line}");
        }
    }
}

pub fn print_results(results: &[SearchHit]) {
    let title_style = Style::new().yellow().bold();
    let url_style = Style::new().cyan().underlined();
    let breadcrumb_style = Style::new().dim();
    let heading_style = Style::new().magenta();
    let index_style = Style::new().white().dim();

    let term_width = console::Term::stdout()
        .size_checked()
        .map(|(_, w)| w as usize)
        .unwrap_or(80);

    for (i, hit) in results.iter().enumerate() {
        if i > 0 {
            println!();
        }

        // Index + title
        println!(
            "{} {}",
            index_style.apply_to(format!("[{}]", i + 1)),
            title_style.apply_to(&hit.title),
        );

        // Breadcrumbs
        if !hit.breadcrumbs.is_empty() {
            println!(
                "    {}",
                breadcrumb_style.apply_to(hit.breadcrumbs.join(" > "))
            );
        }

        // Section headings
        if !hit.headings.is_empty() {
            println!(
                "    {}",
                heading_style.apply_to(format!("# {}", hit.headings.join(" > ")))
            );
        }

        // URL
        println!("    {}", url_style.apply_to(&hit.url));

        // Preview snippet, word-wrapped
        if !hit.preview.is_empty() {
            let indent = "    ";
            let wrap_width = term_width.saturating_sub(indent.len()).max(40);
            let wrapped = textwrap::fill(&hit.preview, wrap_width);
            for line in wrapped.lines() {
                println!("{indent}{line}");
            }
        }
    }

    println!(
        "\n{}",
        Style::new()
            .dim()
            .apply_to(format!("— {} result(s)", results.len()))
    );
}
