<p align="center">
  <img src="server/crates/arachnea-stream/icons/icon.png" alt="Arachnea Stream logo" width="100" />
</p>

# Arachnea Stream

**Your video platforms, together in an interface that feels like yours.**

Explore films, series, anime, documentaries and live channels from several sources. Search across services, build your own home pages and keep your favourites close at hand.

**English** · [Français](README.fr.md)

[Download](https://github.com/HellHibou/arachnea-stream/releases) · [User guide](docs/USER_GUIDE.md) · [Get started](#get-started)

![A personalised Arachnea Stream home page](docs/screenshots/en/home.png)

## Discover more, in one place

Browse each service's own home page, highlights and categories from a shared interface. Looking for a particular title? Search across the enabled services and narrow the results by source or content type.

![Search across video sources](docs/screenshots/en/search.png)

## Expand your catalogue with new sources

Arachnea can support additional services through **YAML source files**, without changing the application's code. These files describe how to find a provider's content and bring it into the shared interface: browsing, search and playback, depending on the source's capabilities.

## Go beyond geographic restrictions

Built-in geographic routing can bypass some location restrictions through **proxies in countries accepted by the provider**. For compatible sources, Arachnea can automatically select a suitable relay to access content normally unavailable from your country. Results depend on relay availability and the provider's checks.

## Make the home page your own

Create a home for movie nights, documentaries or your favourite channels. Combine sections from different services, add category shortcuts, choose featured banners and arrange everything in the order you prefer. Set your favourite home as your landing page.

Keep programmes in your favourites and return to saved viewing progress. Each profile has its own personal space.

## Enjoy watching

Open a programme's details, choose a season and select an episode. The integrated player brings playback, audio and subtitle options together, with fullscreen, an expanded player and picture-in-picture where supported.

Depending on the video, you can also choose quality, change playback speed, browse chapters, continue to the next episode or download the files offered by the player. Subtitle appearance and preferred languages are customisable; subtitle translation is available with a compatible configured translation service.

![Programme details and the integrated player](docs/screenshots/en/entry.png)

## See what's on live

Browse live channels and their TV listings. Move through the guide by date, return to **Now**, and open a channel's current broadcast. Guide coverage depends on the information supplied by each service.

![Live channels and the TV guide](docs/screenshots/en/live.png)

## A personal space for everyone

Choose your profile, avatar, interface language and colour theme. Your home pages, favourites and saved progress follow the same profile when you connect to the same Arachnea instance from another device. Some playback and display choices stay on the device.

![Personal profiles](docs/screenshots/en/profiles.png)

## On your desktop or in your browser

| How you use Arachnea | What you need |
| --- | --- |
| Desktop application | A release for Windows, macOS or Linux |
| Web browser, including on mobile | The address of a running Arachnea instance and an account on it |

The browser interface adapts to smaller screens. Arachnea needs an internet connection to access providers and a connection to its instance to save personal data.

<p align="center">
  <img src="docs/screenshots/en/mobile.png" alt="The video source list in a narrow browser viewport" width="240" />
</p>

## Get started

1. [Download a release](https://github.com/HellHibou/arachnea-stream/releases) for your computer, or open the address supplied by the person hosting your instance.
2. Sign in with an Arachnea user account. For a first installation, open **Administration** from the sign-in screen and create an account under **Users**.
3. Replace the temporary password if requested, then create your first profile.
4. Choose a video service, search for a programme and start exploring.

The [user guide](docs/USER_GUIDE.md) walks you through first-time setup, playback and personalising your home pages.

## About the sources

Arachnea Stream brings third-party sources together; it does not host their media or replace their subscriptions. Available catalogues and player options depend on the enabled services, your location, provider access requirements and the content itself. A source may temporarily become unavailable when its provider changes.

Use the sources and content you are authorised to access, in accordance with applicable laws and provider terms.

## Project and community

- [Contributing](CONTRIBUTING.md)
- [Build and development documentation](docs/BUILDING.md)
- [Self-hosting with Docker](arachnea-docker/README.md)
- [Source format specifications](docs/specifications/)
- [Changelog](CHANGELOG.md)
- [Report a security vulnerability](SECURITY.md)

### Project skills

- #build-yaml-source - Create or update an Arachnea service YAML from source URLs using the maintained YAML specifications.
- #update-readme - Maintain Arachnea README files, build commands, crate summaries and the project skill list.

## License

Arachnea Stream is available under the [MIT license](LICENSE-MIT) or [Apache License 2.0](LICENSE-APACHE), at your option. Unless explicitly stated otherwise, contributions are provided under both licenses, without additional terms or conditions.
