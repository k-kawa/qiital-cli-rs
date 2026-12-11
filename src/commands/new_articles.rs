use crate::article::ArticleRepo;
use crate::config::Config;
use crate::errors::QiitaError;
use crate::slide::SlideRepo;

pub fn run(config: &Config, args: &[String]) -> Result<(), QiitaError> {
    let mut is_slide = false;
    let mut basenames: Vec<String> = Vec::new();

    for arg in args {
        if arg == "--slide" {
            is_slide = true;
        } else {
            basenames.push(arg.clone());
        }
    }

    if is_slide {
        let repo = SlideRepo::build(&config.items_root_dir);
        if basenames.is_empty() {
            match repo.create_new_slide(None)? {
                Some(name) => println!("created: {name}.md"),
                None => eprintln!("Error: failed to create"),
            }
        } else {
            for b in basenames {
                if repo.exists_basename(&b) {
                    eprintln!("Error: '{b}.md' is already exist");
                } else {
                    match repo.create_new_slide(Some(&b))? {
                        Some(name) => println!("created: {name}.md"),
                        None => eprintln!("Error: failed to create"),
                    }
                }
            }
        }
    } else {
        let repo = ArticleRepo::build(&config.items_root_dir)?;
        if basenames.is_empty() {
            match repo.create_new_article(None)? {
                Some(name) => println!("created: {name}.md"),
                None => eprintln!("Error: failed to create"),
            }
        } else {
            for b in basenames {
                if repo.exists_basename(&b) {
                    eprintln!("Error: '{b}.md' is already exist");
                } else {
                    match repo.create_new_article(Some(&b))? {
                        Some(name) => println!("created: {name}.md"),
                        None => eprintln!("Error: failed to create"),
                    }
                }
            }
        }
    }

    Ok(())
}
