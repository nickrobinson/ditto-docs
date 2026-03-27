mod api;
mod display;

use clap::Parser;
use color_eyre::eyre::Result;

#[derive(Parser)]
#[command(name = "ditto-docs", about = "Search Ditto documentation from your terminal")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Parser)]
enum Commands {
    /// Search the Ditto docs
    Search(SearchArgs),
    /// Show the full text of a docs page
    Show(ShowArgs),
}

#[derive(Parser)]
struct SearchArgs {
    /// The search query
    query: Vec<String>,

    /// Maximum number of results to show
    #[arg(short, long, default_value = "10")]
    limit: u32,

    /// Output results as JSON
    #[arg(long)]
    json: bool,

    /// Output only URLs, one per line
    #[arg(long, conflicts_with = "json")]
    urls: bool,

    /// Open the first result in your browser
    #[arg(short, long)]
    open: bool,
}

#[derive(Parser)]
struct ShowArgs {
    /// URL or path of the docs page (e.g. /sdk/latest/deployment/logging)
    page: String,
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    color_eyre::install()?;
    let cli = Cli::parse();

    match cli.command {
        Commands::Search(args) => cmd_search(args).await,
        Commands::Show(args) => cmd_show(args).await,
    }
}

async fn cmd_show(args: ShowArgs) -> Result<()> {
    let content = api::fetch_page(&args.page).await?;
    display::print_page(&content);
    Ok(())
}

async fn cmd_search(args: SearchArgs) -> Result<()> {
    let query = args.query.join(" ");
    if query.is_empty() {
        eprintln!("Please provide a search query.");
        std::process::exit(1);
    }

    let results = api::search(&query, args.limit).await?;

    if results.is_empty() {
        eprintln!("No results found for: {query}");
        return Ok(());
    }

    if args.open {
        if let Some(first) = results.first() {
            open::that(&first.url)?;
        }
    }

    if args.json {
        println!("{}", serde_json::to_string_pretty(&results)?);
    } else if args.urls {
        for hit in &results {
            println!("{}", hit.url);
        }
    } else {
        display::print_results(&results);
    }

    Ok(())
}
