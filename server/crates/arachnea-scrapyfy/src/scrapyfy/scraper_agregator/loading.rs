//! Source collection loading and parser adaptation.

use super::*;

impl ScraperAgregator {
    /// Loads every configured source from a config file using the provided parser.
    ///
    /// # Arguments
    ///
    /// * `group_name` - Group name under which to register the loaded sources.
    /// * `config_path` - Path to the aggregator config file.
    /// * `parse` - Deserializer used to parse each source file content into a query collection raw.
    ///
    /// # Errors
    ///
    /// Returns an error if the config file or one of the source files cannot be loaded or parsed.
    #[allow(dead_code)]
    pub fn add_query_collection_from_config<F, E>(
        &mut self,
        group_name: &str,
        config_path: impl AsRef<Path>,
        parse: F,
    ) -> Result<&mut Self>
    where
        F: Fn(BufReader<fs::File>) -> std::result::Result<ScraperQueryCollectionRaw, E>,
        E: std::error::Error + Send + Sync + 'static,
    {
        let config =
            ServiceInventoryConfig::legacy(&config_path.as_ref().to_string_lossy(), group_name);
        let inventory = ServiceInventory::discover_with(config, |path, _| {
            let reader = BufReader::new(fs::File::open(path)?);
            Ok(parse(reader)?)
        })?;
        self.add_service_inventory_group(Arc::new(inventory), group_name)
    }

    /// Loads every configured source from files using the provided parser.
    ///
    /// # Arguments
    ///
    /// * `group_name` - Group name under which to register the loaded sources.
    /// * `paths` - List of configuration files to load and aggregate.
    /// * `parse` - Deserializer used to parse each file content into a query collection.
    ///
    /// # Errors
    ///
    /// Returns an error if one of the files cannot be loaded or parsed.
    #[allow(dead_code)]
    pub fn add_query_collection_from_files<F, E>(
        &mut self,
        group_name: &str,
        paths: Vec<String>,
        parse: F,
    ) -> Result<&mut Self>
    where
        F: Fn(BufReader<fs::File>) -> std::result::Result<ScraperQueryCollection, E>,
        E: std::error::Error + Send + Sync + 'static,
    {
        if !self.group_order.iter().any(|name| name == group_name) {
            self.group_order.push(group_name.to_string());
        }
        let collections = self
            .queries_collection
            .entry(group_name.to_string())
            .or_insert_with(|| ScraperQueryService {
                name: group_name.to_string(),
                services: Vec::new(),
                json_path: String::new(),
            });

        for path in paths {
            let source_bytes = fs::read(&path).map_err(|error| {
                anyhow::anyhow!("Failed to read source file: {}: {error}", path)
            })?;
            let source_yaml_hash = arachnea_core::crypt::hash62_64(&source_bytes);
            let mut collection = ScraperQueryCollection::from_file_with(&path, &parse)?;
            if collection
                .service_types()
                .is_some_and(|groups| !groups.iter().any(|name| name == group_name))
            {
                continue;
            }
            anyhow::ensure!(
                !collections
                    .services
                    .iter()
                    .any(|source| source.name() == collection.name()),
                "Duplicate runtime source {group_name}/{} from {path}",
                collection.name()
            );
            collection.set_yaml_file_hash(source_yaml_hash.clone());
            collection.set_yaml_hash(source_yaml_hash);
            collection.set_runtime_handles_with_session_store(
                self.proxy_handle.clone(),
                self.local_country.clone(),
                self.session_store.clone(),
            );
            collections.services.push(Arc::new(collection));
        }

        Ok(self)
    }

    /// Loads every configured source from its YAML file.
    ///
    /// # Arguments
    ///
    /// * `group_name` - Group name under which to register the loaded sources.
    /// * `yaml_paths` - List of YAML configuration files to load and aggregate.
    ///
    /// # Errors
    ///
    /// Returns an error if one of the YAML files cannot be loaded or parsed.
    #[allow(dead_code)]
    pub fn add_query_collection_from_files_yaml(
        &mut self,
        group_name: &str,
        yaml_paths: Vec<String>,
    ) -> Result<&mut Self> {
        let inventory = Arc::new(ServiceInventory::from_yaml_files(group_name, &yaml_paths)?);
        if let Some(failure) = inventory.failures(group_name).next() {
            anyhow::bail!("{}", failure.message);
        }
        self.add_service_inventory_group(inventory, group_name)
    }

    /// Loads every configured source from a JSON config file.
    ///
    /// # Arguments
    ///
    /// * `group_name` - Group name under which to register the loaded sources.
    /// * `config_path` - Path to the JSON aggregator config file.
    ///
    /// # Errors
    ///
    /// Returns an error if the config file or one of the source files cannot be loaded or parsed.
    pub fn add_query_collection_from_config_json(
        &mut self,
        group_name: &str,
        config_path: impl AsRef<Path>,
    ) -> Result<&mut Self> {
        let config =
            ServiceInventoryConfig::legacy(&config_path.as_ref().to_string_lossy(), group_name);
        let inventory = Arc::new(ServiceInventory::discover(config)?);
        self.add_service_inventory_group(inventory, group_name)
    }
}
