A tool for dumping codebase information for LLMs

dumpml analyzes a codebase and generates a structured representation
that can be fed to large language models (LLMs). It supports local directories,
individual files, and remote Git repositories.

# CLI Examples

```bash
# Basic usage (current directory, output to stdout)
dumpml

# Scan a specific directory with output to a file
dumpml /path/to/project -o project_dump.md

# Scan with specific output format
dumpml . -o output.xml -f xml

# Filter files using ignore patterns
dumpml . -i "*.log,*.tmp,node_modules/*"

# Include only specific files
dumpml . -I "*.rs,*.toml"

# Show additional metadata in output
dumpml . -smp

# Skip file contents, show only structure
dumpml . --skip-content

# Scan a remote Git repository
dumpml https://github.com/username/repo -o repo_dump.md
```

