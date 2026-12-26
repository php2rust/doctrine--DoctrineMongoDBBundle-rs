//! Port of Doctrine\Bundle\MongoDBBundle\Command\LoadDataFixturesDoctrineODMCommand:
//! `doctrine:mongodb:fixtures:load` loads data fixtures from bundles.
//!
//! `DoctrineMongoDBBundle` source copyright (c) Doctrine Project; distributed under MIT.
//!
//! Upstream: doctrine/mongodb-odm-bundle src/Command/LoadDataFixturesDoctrineODMCommand.php

use std::future::poll_fn;
use std::mem::take;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context as TaskContext, Poll, Wake, Waker};
use std::thread::{self, Thread};

use php2rs_compatibility_tools::value::{Thrown, Value};
use php2rs_doctrine_data_fixtures::executor::{AbstractExecutor, MongoDbExecutor};
use php2rs_doctrine_data_fixtures::purger::{
    MongoDbPurgeMode, MongoDbPurger, MongoDbPurgerInterface, PurgerInterface,
};
use php2rs_doctrine_data_fixtures::{
    DependentFixtureInterface, FixtureInterface, OrderedFixtureInterface, SharedFixtureInterface,
};
use php2rs_doctrine_mongodb_odm::DocumentManager;
use php2rs_doctrine_persistence::{ManagerRegistry, ObjectManager};
use psr_log::{Context, LogLevel, LoggerInterface};
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::helper::question_helper::QuestionHelper;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_option::{self, Shortcut};
use symfony_console::output::output::OutputInterface;
use symfony_console::question::question::Question;
use symfony_console::style::symfony_style::SymfonyStyle;

use super::{array_option, document_manager, string_option};
use crate::loader::SymfonyFixturesLoaderInterface;

const HELP: &str = "The <info>doctrine:mongodb:fixtures:load</info> command loads data fixtures from your application:

  <info>php %command.full_name%</info>

If you want to append the fixtures instead of flushing the database first you can use the <info>--append</info> option:

  <info>php %command.full_name%</info> --append</info>

You can also choose to load only fixtures that live in a certain group:

    <info>php %command.full_name%</info> <comment>--group=group1</comment>

If the collection uses search indexes or encryption, you can use the <info>--purge-with-delete</info> option to keep the collections instead of dropping them when purging the database:

  <info>php %command.full_name%</info> --purge-with-delete";

/// `final class LoadDataFixturesDoctrineODMCommand extends
/// DoctrineODMCommand` (`@internal`).
pub struct LoadDataFixturesDoctrineODMCommand {
    registry: Arc<dyn ManagerRegistry>,
    fixtures_loader: Arc<dyn SymfonyFixturesLoaderInterface>,
}

impl LoadDataFixturesDoctrineODMCommand {
    /// `LoadDataFixturesDoctrineODMCommand::class`.
    pub const CLASS: &'static str =
        "Doctrine\\Bundle\\MongoDBBundle\\Command\\LoadDataFixturesDoctrineODMCommand";

    /// `new LoadDataFixturesDoctrineODMCommand($registry,
    /// $fixturesLoader)`: the command with this handler.
    ///
    /// # Errors
    ///
    /// The errors of the command's `configure()`.
    pub fn command(
        registry: Arc<dyn ManagerRegistry>,
        fixtures_loader: Arc<dyn SymfonyFixturesLoaderInterface>,
    ) -> Result<Command> {
        Command::with_handler(
            Self {
                registry,
                fixtures_loader,
            },
            None,
        )
    }
}

/// What a fixture and a purger return.
type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// The messages of the executor that are not written yet.
///
/// PHP's logger writes to the output; the output belongs to the command
/// here, which writes the messages each time the executor yields.
#[derive(Default)]
struct Messages(Mutex<Vec<String>>);

impl Messages {
    #[expect(
        clippy::disallowed_methods,
        reason = "the lock guards one list: PHP has no locks to poison"
    )]
    fn with<T>(&self, f: impl FnOnce(&mut Vec<String>) -> T) -> T {
        f(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// `new class ($output) extends AbstractLogger`.
impl LoggerInterface for Messages {
    fn log(&self, _level: LogLevel, message: &str, _context: Context) {
        self.with(|messages| {
            messages.push(format!("  <comment>></comment> <info>{message}</info>"));
        });
    }
}

/// Gives the control back to the caller once.
async fn yield_now() {
    let mut yielded = false;
    poll_fn(|context| {
        if yielded {
            return Poll::Ready(());
        }
        yielded = true;
        context.waker().wake_by_ref();
        Poll::Pending
    })
    .await;
}

/// A fixture or a purger, which first gives the control back to the
/// command: the message about it is written before it runs.
struct Announced<T: ?Sized>(Arc<T>);

impl FixtureInterface for Announced<dyn FixtureInterface> {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn load<'a>(
        &'a self,
        manager: &'a Arc<dyn ObjectManager>,
    ) -> BoxFuture<'a, Result<(), Thrown>> {
        Box::pin(async move {
            yield_now().await;
            self.0.load(manager).await
        })
    }

    fn as_ordered(&self) -> Option<&dyn OrderedFixtureInterface> {
        self.0.as_ordered()
    }

    fn as_dependent(&self) -> Option<&dyn DependentFixtureInterface> {
        self.0.as_dependent()
    }

    fn as_shared(&self) -> Option<&dyn SharedFixtureInterface> {
        self.0.as_shared()
    }
}

impl PurgerInterface for Announced<MongoDbPurger> {
    fn purge(&self) -> BoxFuture<'_, Result<(), Thrown>> {
        Box::pin(async move {
            yield_now().await;
            self.0.purge().await
        })
    }
}

impl MongoDbPurgerInterface for Announced<MongoDbPurger> {
    fn set_document_manager(&self, dm: Arc<DocumentManager>) {
        self.0.set_document_manager(dm);
    }
}

/// Wakes the thread that waits for the executor.
struct Unpark(Thread);

impl Wake for Unpark {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

/// `$executor->execute($fixtures, $append)`, with the executor's messages
/// written to `output`.
fn execute(
    output: &mut dyn OutputInterface,
    mut executor: impl AbstractExecutor,
    fixtures: &[Arc<dyn FixtureInterface>],
    append: bool,
) -> Result<()> {
    let messages = Arc::new(Messages::default());
    executor.set_logger(messages.clone());

    let waker = Waker::from(Arc::new(Unpark(thread::current())));
    let mut context = TaskContext::from_waker(&waker);
    let mut execution = executor.execute(fixtures, append);
    loop {
        let result = execution.as_mut().poll(&mut context);
        for message in messages.with(take) {
            output.writeln(&message)?;
        }
        if let Poll::Ready(result) = result {
            return result.map_err(ConsoleError::Thrown);
        }
        thread::park();
    }
}

impl CommandHandler for LoadDataFixturesDoctrineODMCommand {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command
            .set_name("doctrine:mongodb:fixtures:load")?
            .set_description("Load data fixtures to your database.");
        for (name, mode, description) in [
            (
                "group",
                input_option::VALUE_IS_ARRAY | input_option::VALUE_REQUIRED,
                "Only load fixtures that belong to this group (use with --services)",
            ),
            (
                "append",
                input_option::VALUE_NONE,
                "Append the data fixtures instead of flushing the database first.",
            ),
            (
                "dm",
                input_option::VALUE_REQUIRED,
                "The document manager to use for this command.",
            ),
            (
                "purge-with-delete",
                input_option::VALUE_NONE,
                "Purge the database using deleteMany() instead of dropping and recreating the collections.",
            ),
        ] {
            command.add_option(
                name,
                Shortcut::None,
                Some(mode),
                description,
                Value::Null,
                SuggestedValues::None,
            )?;
        }
        command.set_help(HELP);
        Ok(())
    }

    fn overrides_execute(&self) -> bool {
        true
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let dm = document_manager(&*self.registry, string_option(input, "dm")?.as_deref())?;
        let append = input.get_option("append")?.is_truthy();

        if input.is_interactive() && !append {
            let question = Question::confirmation(
                "Careful, database will be purged. Do you want to continue (y/N) ?",
                false,
                None,
            );
            if !QuestionHelper::default()
                .ask(input, output, &question)?
                .is_truthy()
            {
                return Ok(0);
            }
        }

        let groups = array_option(input, "group")?;
        let fixtures = self
            .fixtures_loader
            .get_fixtures(&groups)
            .map_err(ConsoleError::Thrown)?;
        if fixtures.is_empty() {
            let in_groups = if groups.is_empty() {
                String::new()
            } else {
                format!(" in the groups ({})", groups.join(", "))
            };
            SymfonyStyle::new(input, output)?.error(&[&format!(
                "Could not find any fixture services to load{in_groups}."
            )])?;

            return Ok(1);
        }

        let purger = MongoDbPurger::new(Some(Arc::clone(&dm)));
        if input.get_option("purge-with-delete")?.is_truthy() {
            purger.set_purge_mode(MongoDbPurgeMode::Delete);
        }

        let purger: Arc<dyn MongoDbPurgerInterface> = Arc::new(Announced(Arc::new(purger)));
        let fixtures: Vec<Arc<dyn FixtureInterface>> = fixtures
            .into_iter()
            .map(|fixture| Arc::new(Announced(fixture)) as _)
            .collect();
        execute(
            output,
            MongoDbExecutor::new(dm, Some(purger)),
            &fixtures,
            append,
        )?;

        Ok(0)
    }
}
