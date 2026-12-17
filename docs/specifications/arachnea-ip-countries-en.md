# arachnea-ip-countries YAML format specification

Declare `service_types: [arachnea-ip-countries]` at the YAML root. The bundled
`services/services.json` inventory imports the existing group manifests; explicit
service types determine registration independently of the directory. Legacy YAML
without this field inherits the configured manifest branch group. Discovery,
identity and multitype rules are described in the [common specification](arachnea-scrapyfy-en.md#16-service-registration-servicesjson).

## 1. Overview

An arachnea-ip-countries collection declares one or more IP geolocation
sources. Each query produces records of type `application/arachnea-ip-country`
that the `ScrapyfyIpCountryDataProvider` module in `arachnea-scrapyfy`
consumes to resolve the country code of an IP address.

This document only describes fields specific to the IP-country format. The
general structure of a YAML file (`id`, `constants`, `parameters`, `http`, `queries`,
`entries`, `actions`, etc.) is documented in [the common YAML specification](arachnea-scrapyfy-en.md).

---

## 2. Media type

```yaml
media_types:
  - application/arachnea-ip-country
```

Every query in the collection must declare this media type. It enables the
engine to route results to `ScrapyfyIpCountryDataProvider`.

---

## 3. Output data structure

The `resolve_ip_country` query receives an `ip` parameter (the address to
resolve) and returns a result row containing at least the country
code. The following fields are available:

| YAML field | YAML type | Required | Description |
|---|---|---|---|
| `country_code` | `string` | yes | ISO 3166-1 alpha-2 country code (e.g. `FR`, `US`). The provider normalises to uppercase. |
| `query_ip` | `string` | no | The IP address that was queried (useful for debugging or verification). |

The `country_code` field is required. Without it the record is ignored by
the provider.

The `row_pointer: "/"` setting indicates that the JSON response is a single
object (not an array). With this setting, the scraper treats the root object
as the single result row.

---

## 4. Query parameter

The `resolve_ip_country` query expects an `ip` parameter passed through
execution parameters. This parameter is injected into the `query_url`
template:

```yaml
query_url: "{base_url}/{ip}"
```

For example, with `ip=192.0.2.1` and `base_url=https://geo.example.org/lookup`,
this requests `https://geo.example.org/lookup/192.0.2.1`.

---

## 5. Complete example

This fictional API returns a root object with `country_code` and `ip` fields.
The domain and documentation IP address are illustrative, not live test inputs.

```yaml
id: example-geolocation
service_types: [arachnea-ip-countries]
title: "Example IP geolocation"
description:
  en: "Fictional API illustrating country-code extraction for an IP address."
http:
  mode: direct

constants:
  - name: base_url
    value: https://geo.example.org/lookup
    description: Base URL for the fictional JSON endpoint.

queries:
  - name: resolve_ip_country
    scraper_type: json
    base_url: "{base_url}"
    query_url: "{base_url}/{ip}"
    media_types:
      - application/arachnea-ip-country
    row_pointer: "/"
    entries:
      - name: country_code
        type: string
        pointer: /country_code
      - name: query_ip
        type: string
        pointer: /ip
```

---

## 6. Mapping to `IpCountryRecord`

Fields extracted by the scraper map to Rust code as follows:

- `country_code` → `IpCountryRecord.country` (`String`, normalised to uppercase)
- The IP address comes from the call parameter, not from the YAML result
- `source` is set statically in code (e.g. `"example-geolocation"`)



---

## 7. Naming conventions

### 7.1 Collection group

The collection group used by `ScrapyfyIpCountryDataProvider` is
`arachnea-ip-countries` (constant `IP_COUNTRY_GROUP_NAME` in the code).

### 7.2 Query

The explicit-address query must be named `resolve_ip_country`. The optional
outbound-country query is `resolve_current_country` (section 9). These names are expected by
both `ScrapyfyIpCountryDataProvider` and `ScrapyfyProxyDataProvider` when
they call the scraper engine.

### 7.3 HTTP mode

Geolocation APIs are typically simple services without Cloudflare protection.
The `direct` mode is recommended:

```yaml
http:
  mode: direct
```

---

## 8. Persistence

IP-country resolutions are persisted in a JSON file (default
`data/ip-countries.json`). The file is atomically rewritten via a temporary
file (`data/ip-countries.json.tmp`) to prevent corruption on crash. The
codec used is JSON pretty-print (`JsonIpCountryCodec`).

Persistent file format:

```json
[
  {
    "ip": "192.0.2.1",
    "country": "US",
    "source": "resolver"
  }
]
```

The `source` field is `"resolver"` for entries added during on-the-fly
resolution, and may be `"example-geolocation"` or other values for bulk refreshes.

## 9. Current outbound-country query

`resolve_current_country` determines the country of the application's public
outbound connection. It takes **no `ip` input**. Query the provider's endpoint
for the calling IP rather than interpolating an absent `{ip}`. Return the same
`country_code` and optional `query_ip` fields as `resolve_ip_country`.

Add this second query to the complete example's `queries` list:

```yaml
  - name: resolve_current_country
    scraper_type: json
    base_url: "{base_url}"
    query_url: "{base_url}"
    media_types: [application/arachnea-ip-country]
    row_pointer: "/"
    entries:
      - name: country_code
        type: string
        pointer: /country_code
      - name: query_ip
        type: string
        pointer: /ip
```

The runtime trims and uppercases the extracted country string; it does not
validate membership in the ISO list here. Emit a nonblank alpha-2 code only.
Provider failure messages, arbitrary strings and whitespace-only responses are
not valid countries. `query_ip` is diagnostic: batch records use the requested
IP and do not validate it against `query_ip`. Do not use that field as a trust check.

## 10. Authoring and validation checklist

1. Place the YAML in `server/services/arachnea-ip-countries/` and register it in
   `services.json`, using the common specification's manifest format.
2. Implement `resolve_ip_country` for explicit addresses and
   `resolve_current_country` if outbound-country detection is needed.
3. Keep `http.mode: direct` for outbound-country detection; routing the
   detection request through a proxy would observe that proxy's outbound country.
4. Declare the provider media type on both queries. Use `row_pointer: "/"` for
   a root object, and a pointer to repeated objects only for an array response.
5. Confirm that unsupported IPs and provider errors cannot be mistaken for
   countries. The consumer uses the first row with a non-empty country value.
6. Declare only parameters actually interpolated by the query. A constant does
   not alter a request unless its value is used in the URL, headers or body.
7. Check valid YAML, final JSON, manifest activation and live API output separately.
   Persistence is managed by the application; it is not a service YAML field.

### Generic examples

The fictional collection in section 5 demonstrates explicit-IP resolution; the
query in section 9 demonstrates outbound-country detection. Adapt their URLs
and field pointers to the response being mapped.
