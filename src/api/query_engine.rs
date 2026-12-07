use std::io::{Error, ErrorKind};

use tokio::runtime::Runtime;

/// QueryEngine is a structure that helps create queries to the Overpass API.
/// It allows us to make lower level API calls (with the Overpass QL) as well as some higher level
/// API calls such as just fetching a place of interest or a polygon of interest.
#[derive(Clone, Debug, Default)]
pub struct QueryEngine {
    client: reqwest::Client,
    base_url: String,
    way_filters: Vec<String>,
    user_agent: Option<String>,
}

impl QueryEngine {

    /// Creates a new instance of the query engine with the base url set to:
    ///
    /// <https://overpass-api.de/api/interpreter>
    ///
    /// No user agent is set by default. The Overpass API requires requests to identify
    /// themselves with a user agent, so use [`Self::with_user_agent`] before querying.
    ///
    /// QueryEngine also has a default set of filters for ways. The filter is currently set to only
    /// fetch roads that can be driven on with a car. However, you might be interested in
    /// footpaths, railroads, etc. If you would like to change the filter, take a look at
    /// <https://wiki.openstreetmap.org/wiki/Key:highway> for more information on the options
    /// available.
    ///
    /// Note that these filters are only applied when using higher level api calls such as
    /// [`Self::query_place`]. The lowest level api call, [`Self::query`] directly sends your query to the api
    /// without any modification.
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::new(),
            base_url: "https://overpass-api.de/api/interpreter".to_string(),
            way_filters: vec![
                String::from("motorway"),
                String::from("trunk"),
                String::from("primary"),
                String::from("secondary"),
                String::from("tertiary"),
                String::from("unclassified"),
                String::from("residential"),
                String::from("service")
            ].into_iter().collect(),
            user_agent: None,
        }
    }

    /// Getter for the base URL that the QueryEngine uses.
    pub fn url(&self) -> &str {
        &self.base_url
    }

    /// Set a new url to query. Meant to be used in a functional style
    ///
    /// ```rust
    /// use osmgraph::api::QueryEngine;
    ///
    /// let engine = QueryEngine::new()
    ///     .with_url("www.url_example.com".to_string());
    /// ```
    pub fn with_url(&self, new_url: String) -> Self {
        Self {
            base_url: new_url,
            ..self.clone()
        }
    }

    /// Getter for the default way filters used in queries.
    pub fn filters(&self) -> &Vec<String> {
        &self.way_filters
    }

    /// Set new way filters in queries. Meant to be used in a functional style
    ///
    /// ```rust
    /// use osmgraph::api::QueryEngine;
    ///
    /// let engine = QueryEngine::new()
    ///     .with_filters(vec![String::from("motorway")]);
    /// ```
    pub fn with_filters(&self, new_filters: Vec<String>) -> Self {
        Self {
            way_filters: new_filters,
            ..self.clone()
        }
    }

    /// Getter for the user agent that is sent with each request, if one has been set.
    pub fn user_agent(&self) -> Option<&str> {
        self.user_agent.as_deref()
    }

    /// Set the user agent that will be sent with each request. Meant to be used in a functional
    /// style
    ///
    /// The Overpass API requires every request to identify itself with a user agent, so queries
    /// will fail until this is set.
    ///
    /// ```rust
    /// use osmgraph::api::QueryEngine;
    ///
    /// let engine = QueryEngine::new()
    ///     .with_user_agent("myapp/0.1".to_string());
    /// ```
    pub fn with_user_agent(&self, user_agent: String) -> Self {
        Self {
            user_agent: Some(user_agent),
            ..self.clone()
        }
    }

    /// Given an area name, like "Manhattan" or "Germany", and an admin level, return the nodes and
    /// ways for that specific area.
    ///
    /// Admin level is a number that represents the scope of area you are interested in. In
    /// general:
    /// admin_level=2: Usually represents countries
    /// admin_level=4: Often represents states, provinces, or regions
    /// admin_level=6: May represent counties or districts
    /// admin_level=8: Often represents municipalities, cities, or towns
    /// admin_level=10: May represent neighborhoods or suburbs
    ///
    /// If you don't want to worry about admin levels, it is not required but will generally
    /// improve the results of your query.
    ///
    pub async fn query_place(&self, area_name: String, admin_level: Option<usize>) -> Result<String, Error> {

        let this_admin_level: String = match admin_level {
            Some(num) => format!("[admin_level={num}]"),
            None => "".to_string(),
        };

        let way_filter: String = match &self.way_filters.len() {
            0 => "(area.searchArea)".to_string(),
            _ => {
                format!("[\"highway\"~\"{}\"](area.searchArea)",
                    &self.way_filters.join("|"))
            }
        };

        //Return a query with the specified city name
        self.query(format!(r#"
            [out:json][timeout:25];
            area[name="{area_name}"]{this_admin_level}->.searchArea;

            //Find all ways according to filter
            (
              way{way_filter};
            );

            //Get nodes associated with ways defined before
            (._; >;);

            out body; >;

            out skel qt;"#
        )).await
    }

    /// This function does the same thing as [`Self::query_place`] but waits for the request to complete
    pub fn query_place_blocking(&self, area_name: String, admin_level: Option<usize>) -> Result<String, Error> {
        Runtime::new()?
            .block_on(self.query_place(area_name, admin_level))
    }

    /// Given a closed polygon, return all of the nodes and ways within that polygon.
    ///
    /// **Note**: the first and last element of the vector must be the same!
    ///
    /// ```
    pub async fn query_poly(&self, polygon: Vec<(f64, f64)>) -> Result<String, Error> {

        assert!(polygon[0] == polygon[polygon.len()-1], "Beginning and end of polygon must be the same point!");

        let polyline_string: String = polygon
            .iter()
            .map(|(lat, lon)| format!("{lat} {lon}"))
            .collect::<Vec<String>>()
            .join(" ");

        let way_filter: String = match &self.way_filters.len() {
            0 => "".to_string(),
            _ => {
                format!("[\"highway\"~\"{}\"]",
                    &self.way_filters.join("|"))
            }
        };

        //Return a query with the specified city name
        self.query(format!(r#"
            [out:json][timeout:25];

            //Get the ways from the polygon
            way{way_filter}(poly:"{polyline_string}");

            //Get the nodes and anything else on the way
            (._; >;);

            out body; >;

            out skel qt;"#
        )).await
    }

    /// This function does the same thing as [`Self::query_poly`] but waits for the request to complete
    pub fn query_poly_blocking(&self, polygon: Vec<(f64, f64)>) -> Result<String, Error> {
        Runtime::new()?
            .block_on(self.query_poly(polygon))
    }

    /// Requests data from the Overpass API given a particular query. The query must conform to the
    /// Overpass Query Language.
    ///
    /// Fails if no user agent has been set with [`Self::with_user_agent`]; the Overpass API
    /// requires requests to identify themselves.
    pub async fn query(&self, query: String) -> Result<String, Error> {

        let user_agent = self.user_agent.as_deref().ok_or_else(|| Error::new(
            ErrorKind::InvalidInput,
            "No user agent set. The Overpass API requires one; set it with `QueryEngine::with_user_agent`.",
        ))?;

        let response = self.client
            .post(&self.base_url)
            .header("Content-Type", "application/x-www-form-urlencoded")
            .header("User-Agent", user_agent)
            .body(format!("data={}", query))
            .send()
            .await
            .map_err(|e| Error::new(ErrorKind::Other, e))?;
        
        let status = response.status();
        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_owned())
            .unwrap_or(String::from(""));

        let body = response.text()
            .await
            .map_err(|e| Error::new(ErrorKind::Other, e))?;

        // Overpass sometimes returns 200 + HTML on failure
        if !status.is_success() || content_type.contains("text/html") || body.trim_start().starts_with('<') {
            return Err(Error::new(ErrorKind::Other, body));
        }

        Ok(body)
    }

    /// Behaves the same as [`Self::query`], but will wait for the function to finish before continuing.
    pub fn query_blocking(&self, query: String) -> Result<String, Error> {
        Runtime::new()?
            .block_on(self.query(query))
    }
}
