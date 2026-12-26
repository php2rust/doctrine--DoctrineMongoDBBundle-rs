//! Tests of php2rust-doctrine-mongodb-odm-bundle: the upstream tests,
//! ported, and the recordings of `scripts/record.sh`. One binary; each
//! `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod apm {
    mod stopwatch_command_logger_test;
}
mod cache_warmer_test;
mod command {
    mod doctrine_odm_command_test;
    mod encryption {
        mod diagnostic_command_test;
    }
    mod info_doctrine_odm_command_test;
    mod load_data_fixtures_doctrine_odm_command_test;
}
mod compiler {
    mod doctrine_mongodb_mappings_pass_test;
}
mod configuration_recorded;
mod configuration_test;
mod container_test;
mod data_collector {
    mod command_data_collector_test;
}
mod di_support;
mod doctrine_mongodb_extension_test;
mod document_value_resolver_functional_test;
mod dump;
mod extension_recorded;
mod fixture_integration_test;
mod fixtures;
mod form {
    mod types {
        mod document_type_test;
        mod type_guesser_test;
    }
}
mod kernel_test;
mod kernels;
mod manager_registry_test;
mod mapping {
    mod driver {
        mod xml_driver_test;
    }
}
#[cfg(feature = "messenger")]
mod messenger_test;
mod repository {
    mod container_repository_factory_test;
}
#[cfg(feature = "web-profiler")]
mod profiler_panel_test;
#[cfg(feature = "security-bundle")]
mod security_test;
mod service_repository_test;
mod test_case;
mod test_kernel;
mod validator {
    mod constraints {
        mod unique_test;
    }
}
mod yaml_mongodb_extension_test;
