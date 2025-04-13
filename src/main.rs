use dumpml::*;

pub fn main() -> Result<()> {
    // Example usage
    let args: Vec<String> = std::env::args().collect();
    let input = args.get(1).cloned().unwrap_or_else(|| ".".to_string());

    let dump = DumpML::new(DumpMLOpts { input })?;

    let subject = dump.subject();

    println!("Subject info:");
    println!("  Root: {:?}", subject.root);
    println!("  File: {:?}", subject.file);

    if let Some(remote) = subject.remote.as_ref() {
        println!("  Remote URL: {}", remote.url);
        println!("  Owner: {}", remote.owner);
        println!("  Name: {}", remote.name);
        println!("  Branch: {:?}", remote.branch);
        if let Some(tree) = remote.tree.as_ref() {
            println!("  Tree: {}", tree);
        }
        if let Some(blob) = remote.blob.as_ref() {
            println!("  Blob: {}", blob);
        }
    }

    Ok(())
}
