# Arachnea Stream user guide

**English** · [Français](USER_GUIDE.fr.md) · [About the project](../README.md)

This guide covers everyday use of Arachnea Stream, from signing in to creating personalised home pages. The screenshots show the web interface; the desktop application shares the same main features. Visible programmes and available controls depend on the enabled services.

The [Administration section](#10-administration) covers managing the instance, its accounts, sources and shared settings.

## Contents

- [1. Get started](#1-get-started)
- [2. Find your way around](#2-find-your-way-around)
- [3. Find a programme](#3-find-a-programme)
- [4. Watch a video](#4-watch-a-video)
- [5. Choose audio and subtitles](#5-choose-audio-and-subtitles)
- [6. Return to favourites and saved progress](#6-return-to-favourites-and-saved-progress)
- [7. Build your own home pages](#7-build-your-own-home-pages)
- [8. Watch live channels](#8-watch-live-channels)
- [9. Manage profiles and preferences](#9-manage-profiles-and-preferences)
- [10. Administration](#10-administration)
- [11. Solve common problems](#11-solve-common-problems)

## 1. Get started

### Open Arachnea

**On a computer:** get the package for Windows, macOS or Linux from the [release page](https://github.com/HellHibou/arachnea-stream/releases), install it with your operating system and launch Arachnea. For a portable archive, extract the complete folder before running the executable and keep its companion files alongside it.

| System | Usual installation |
| --- | --- |
| Windows | Open the `.exe` or `.msi` installer and follow the wizard. For the portable version, extract the `.zip` and run `arachnea.exe`. |
| macOS | Open the `.dmg`, copy the application to Applications and open it. |
| Linux | Install the `.deb` or `.rpm` with your package manager, or allow the `.AppImage` to execute in its file properties and open it. |

**In a browser:** open the instance address supplied by the person hosting it. On mobile, use that same address in your browser. The instance must stay running and be reachable from your device.

If you have just installed Arachnea and have no account, go to [first-time setup](#10-administration).

### Sign in

1. Enter your **Arachnea** login and password.
2. Click **Sign in**.
3. If asked to change your password, enter the current password, the new one and its confirmation, then submit.
4. On first use, choose a profile name, avatar, language and theme.
5. Finish the guide with **Start watching**. If profiles already exist, select the one you want to use.

Your Arachnea account, administrator access and video-provider accounts are separate. A provider password cannot be used to sign in to Arachnea.

## 2. Find your way around

![Video services and navigation](screenshots/en/sources.png)

| Element | Purpose |
| --- | --- |
| **Home** in navigation | Return to the source list |
| Custom homes | Open the pages you have composed |
| **Video Services** | Choose a provider's catalogue |
| Magnifying glass | Open search |
| **Lives** in navigation | Open channels and the TV guide |
| Profile avatar | Switch or manage profiles, open settings and sign out |
| Arachnea logo | Return to your configured landing page |

On narrow screens, the navigation button opens the side menu. Close it to give the content its full width again.

## 3. Find a programme

### Browse a service

1. Open the source list or expand **Video Services**.
2. Select a service.
3. Browse its banners, categories and sections.
4. Open the details of a programme that interests you.

On a computer, leave the pointer over a card to reveal its preview where available. Rows scroll horizontally; the chevron beside a section title switches to multiple rows when that layout is offered.

To keep a section at the top of a service home, make editing buttons visible in settings, then use **Pin group**. The arrows reorder pinned groups; **Unpin group** removes the pin. These choices belong to your profile and the relevant service.

### Search

1. Click the magnifying glass.
2. Enter a title or keywords and submit your search.
3. Use the service or content-type filters to narrow the results.
4. Select a card to open its programme details or category.

With no service restriction, search queries the enabled sources that support it. Catalogues and available filters may differ between services.

![Search and filters](screenshots/en/search.png)

## 4. Watch a video

### Open a film or episode

1. Open the programme's details and read its description.
2. For a series, choose a season and select the episode you want.
3. Start playback with the player's play button.
4. If several players are offered, use **Servers** to choose another when necessary.

A **Source entry** link lets you view the programme on its provider's website. A trailer or recommendations may also be available.

![Programme details and player](screenshots/en/entry.png)

### Use the controls

Move the pointer or tap the video to show the controls. In a compact player, open **More controls** to access the grouped tools.

| Control | Purpose |
| --- | --- |
| Play / pause and progress bar | Start, pause or seek in the video |
| Volume | Adjust or mute the sound |
| Fullscreen | Fill the screen; press Escape to leave on a computer |
| Expanded player | Make the player larger within the page |
| Picture-in-picture | Open a small video window where supported by the browser |
| Quality | Choose an offered quality or automatic mode |
| Playback speed | Adjust playback speed |
| Chapters | Jump to a passage identified by the provider |
| Autoplay options | Enable episode continuation and the offered automatic skips |
| Servers | Choose another available player |
| Downloads | Save the offered files or a video frame where the player permits it |

Controls appear only where supported. Intro and credits skipping require the corresponding chapter markers. Video download requires a file offered by the source: it is not available for every stream. Frame capture is unavailable during protected playback.

An embedded external player may have its own controls and different capabilities from Arachnea's player. In **Confirmation** security mode, you may need to click **Load player** before it opens.

### Save a file or video frame

Open **Downloads** and select an offered item: a video file, subtitles, chapters or timeline previews (a “storyboard”). Subtitles generated by translation may also be available after generation. Follow the download in your browser.

To save the displayed video image, choose **Take a screenshot** from the same menu. This saves the video frame without the application interface. The action may be absent or fail depending on video protection and access.

### Use several desktop tabs

In the desktop application, you can use several tabs when that navigation mode is active. A hidden tab may continue playing: pause it if you no longer want to hear it. Closing a tab stops its page. In a browser, use the browser's regular tabs.

## 5. Choose audio and subtitles

### For the current video

1. Open **Audio track** to choose an available track.
2. Open **Subtitles**, then select a language or turn them off.
3. In subtitle settings, adjust their appearance and, if necessary, their **Delay (s)**: positive values delay subtitles; negative values bring them forward.

The provider must supply the corresponding tracks. These settings cannot remove subtitles burned into the video image.

### Save your preferences

1. Open **Settings** from the avatar or navigation.
2. Under **Preferred audio languages** and **Subtitles**, set your preferred languages, their priority order and audio description if wanted.
3. Adjust subtitle appearance: font, size, colours, background and edges.
4. Click **Save**.

Integrated translation requires a usable source subtitle track and a compatible translation service enabled by the administrator. **Generate by translation** allows generation when a preferred language is missing; it does not add a dubbed audio track.

You can also enable **Allow browser subtitle translation**, select a track and use the browser's page translation command. Results depend on the browser; this option does not translate burned-in subtitles, external players or the native picture-in-picture video display.

## 6. Return to favourites and saved progress

1. On a programme's details page, use **Add bookmark**.
2. Find it under **Bookmarks** on the relevant home page. On a custom home, enable **Show bookmarks** if necessary.
3. Reopen the programme to return to saved progress where resume is available.
4. To remove it, use **Remove bookmark**.

Service home pages show their own bookmarks. Bookmarks and their progress belong to the selected profile: check your profile if they seem to be missing.

Progress is saved periodically and when playback is interrupted. Before closing the application, allow pending saves to finish. Abrupt shutdown or a lost connection may lose the latest unsaved seconds. Personal changes have no offline save mode.

## 7. Build your own home pages

![A personalised home page](screenshots/en/home.png)

### Create a home

1. If editing controls are hidden, open **Settings → Display → Editing buttons**, make them visible and save.
2. Use the management control beside the **Home** group in navigation.
3. Click **Create a home** and give it a distinct name.
4. Use **Add content from a service…** and select the elements you want: banners, categories or sections.
5. Review the draft, then click **Save**.

You can also start from a service with **Create from this service home**, or use the add-to-home button beside a category or section. Choose an existing home or create one, then prepare and save the draft.

### Choose what a category contributes

| Choice | Result |
| --- | --- |
| **Shortcut** | A link to the category on your home page |
| **Category content** | The category's sections directly on your home, where the service supports it |
| One specific section | Only the selected section |

The editor keeps only the elements you explicitly add. Providers' catalogues change: an added item is a reference to their content, not a video copy stored by Arachnea.

![Custom home editor](screenshots/en/home-editor.png)

### Arrange your home and make it the default

Use **Move up** and **Move down** to reorder elements. You can customise titles and display options, remove contributions, show bookmarks or merge sections by title. Save to apply changes; **Cancel** discards the draft.

In home management, check the home you want to open at startup and when clicking the logo. Uncheck it to return to **All**, meaning the source list. The **Home** navigation link remains a shortcut to that list.

Deleting a home removes its composition. Removing a category or section from that home does not delete the provider's content. If a reference can no longer be found, open the editor to replace or remove it.

## 8. Watch live channels

1. Choose **Lives** in navigation.
2. Click a channel's name or logo to open its current stream.
3. Browse the **TV guide** and change the day with the arrows or date field.
4. Use **Now** to return to the current day and time, or **Refresh** to reload listings.

![Live channels and TV guide](screenshots/en/live.png)

The guide scrolls horizontally and vertically. On a computer, leave the pointer over a programme to read the available details. Times are shown in your local time zone.

Only programmes identified as currently airing with known start and end times can be selected to open live playback. Past or future programmes do not start a replay or schedule a recording. The channel name or logo always lets you request its current stream, even while viewing another date.

Some channels have no listings or only a few slots. **End time unavailable** means information is missing. If refreshing fails, the last guide may remain visible with a warning: it may be out of date.

## 9. Manage profiles and preferences

### Switch or edit a profile

1. Click your avatar.
2. Choose **Switch profile** to enter another space, or **Manage profiles** to manage them.
3. In management, create a profile or use **Edit** to change its name and avatar.
4. Save your changes.

![Profile management](screenshots/en/profiles-management.png)

The default limit is three profiles per account; the administrator can change it. Each profile has its own homes, bookmarks, progress and preferences. Profiles are not separate accounts with individual passwords.

Deleting a profile removes its personal data and requires confirmation. Check the name before confirming.

### Adjust the interface

Open **Settings** from the avatar or navigation. The sections let you change language, theme, thumbnails, layouts, backgrounds and player preferences. On a large screen, use the list on the left to jump to a section.

![Interface and player settings](screenshots/en/settings.png)

Click **Save** to apply the draft or **Cancel** to discard it. If another device has changed the same settings, review the offered values before reapplying your changes.

| Follows the same profile on the same instance | Stays on the device or browser |
| --- | --- |
| Profile identity, language and theme | Volume and mute |
| Homes, pinned sections, bookmarks and saved progress | Selected quality, episode autoplay and automatic skips |
| Profile audio and subtitle preferences | Expanded-player default, browser translation permission and navigation state |

To change your Arachnea password, open **Manage profiles**, then fill in **Change password** with the current password, the new one and its confirmation. Submit with **Save password**. This changes the account password for all its profiles.

To sign out, open the avatar menu and choose **Sign out**. If you forget your Arachnea password, ask the administrator to reset it: this closes the account's sessions and requires another password change.

## 10. Administration

This section is for the person installing or managing the Arachnea instance. Administrator settings affect the whole instance and its users. Personal playback, theme and home preferences remain in the public interface.

### 10.1. Open the console and sign in

Click **Administration** on the public sign-in screen. In the desktop application, you can also use **Settings → Administration → Open administration** to open the dedicated window.

In a browser, the console is under `admin/` at your instance address: for example `http://localhost:8080/admin/`, or `http://localhost:8080/arachnea/admin/` when an `arachnea` root is configured.

| Usage mode | Administrator access |
| --- | --- |
| Desktop application, native administration window | No additional administrator sign-in |
| Browser connected to an instance in server mode | Sign in with the administrator password |

The administrator password is separate from Arachnea user-account passwords and video-provider passwords. On first server startup without a permanent password, a temporary password is printed in its startup output.

To set or change the permanent password in server mode:

1. Open **Settings → Change Admin Password**.
2. Enter the current password if a permanent password already exists.
3. Choose a new password of at least eight characters and confirm it.
4. Click **Change Password**.

Use **Log out** to end the administrator browser session. The web server and administrator password configuration cards are not offered in the native desktop window; its settings focus on the application and profiles.

### 10.2. Read the dashboard

The console opens on **Dashboard**. Each card shows the enabled service count against the group's total. Click a card to open its group, or use the side navigation. **Refresh** reloads the indicators.

| Group | Purpose |
| --- | --- |
| **Stream services** | Video providers' catalogues, searches, programme details and live channels |
| **Streaming hosters** | Resolve the players used by some sources |
| **Proxies** | Providers of relay lists for geographic routing |
| **IP countries** | Detect the country of an IP address and the connection's country |
| **Translation services** | Providers used to translate subtitles |

The dashboard also reports missing user accounts or a permanent administrator password. Counts describe service activation: they do not verify playback of every programme.

The language selector and light/dark button in the top bar adjust the console's appearance independently of the public profile.

### 10.3. Manage user accounts

**Create the first account or an additional account:**

1. Open **Users**, then click **Add**.
2. Enter the **Login** and **Temporary password**.
3. Choose whether **The user must change the password at the next sign-in**. This option is enabled by default when creating an account.
4. Click **Create account** and wait for confirmation.
5. Give the credentials to the user. They sign in to the public interface and create their first profile.

**Reset a forgotten password:** use **Reset password** on the account's row, enter a new temporary password and submit. This revokes the account's sessions and requires a password change at the next sign-in.

The **Change required** column also lets you require a change at the next sign-in without choosing a replacement password for the user.

**Delete an account:** use its row's delete action, check the login in the confirmation and submit. Deletion removes the account, its sessions, all its profiles and their personal data. It cannot be undone.

**Refresh** reloads the list. If creation or deletion was not confirmed, refresh before trying again. A refreshed list cannot establish which password was saved after an interrupted reset.

### 10.4. Set the profile limit

1. Open **Settings → User profiles**.
2. Set **Maximum profiles per account** to a positive whole number.
3. Click **Save profile limit**, the button belonging to this card.

The default limit is three profiles. Lowering it keeps existing profiles and prevents new creation while the limit is reached. The limit applies to each account; it does not set the instance's account count.

### 10.5. Enable sources, credentials and options

**Choose sources:**

1. Open the relevant group, such as **Stream services**.
2. Use **Search services** and available filters, such as **Languages**, **Countries** or **Content**, to find a source.
3. Turn its switch on or off.
4. If the interface reports that a reload is required, click **Reload Configuration** and check the result.
5. Return to the public interface and reload the page to check the affected catalogue.

The bulk switch affects only the services displayed by the filters. If a bulk operation fails, check each source's state: some changes may already have been saved.

The activation **Reset to default** action restores the default choice supplied for that source; it does not remove its credentials or reset user profiles.

**Supply provider credentials:** open **Credentials** on the source, enter the provider login and password and click **Save**. If a provider account is required, **Create account** opens its website. Use an account with a username or email address and password: sign-in through Google or another OAuth provider is not supported by this form.

When enabling a source with missing required credentials, choose **Add credentials & activate**, or **Activate without credentials** if you want to proceed that way. Activation alone does not provide an account or subscription. **Clear** removes the credentials stored by Arachnea without deleting the provider account.

**Change a source option:** open **Options** where offered, edit the fields and save. **Restore defaults** prepares a draft that still needs to be saved; **Cancel** discards it. Then reload configuration when requested. Available options depend on the source, such as a website address or national edition.

The console manages sources that are already installed. Adding a new YAML source and registering it in the service files is an installation task; see the [source guide](specifications/arachnea-stream-en.md) and [contribution guidance](../CONTRIBUTING.md).

### 10.6. Prepare geolocation and translation

**For geographic routing:** enable the relevant providers under **Proxies** and **IP countries**, then reload configuration if needed. Compatible sources can then request relays in countries accepted by their providers. Proxy lists are loaded on demand; reloading configuration does not guarantee that a relay will be immediately available.

Under **Settings → Application → Current Country**, leave the field empty for automatic detection, or enter your actual country using two uppercase letters, such as `FR`, `BE` or `LU`, to override detection. This field tells Arachnea the starting country: entering `FR` does not turn your connection into a French connection or select a French proxy by itself.

Access to a geographically restricted video depends on available relays and the provider's checks. If no suitable relay is found, a direct connection may be attempted and may still be rejected by the provider.

**For subtitle translation:** open **Translation services**, enable a compatible provider and supply its credentials or options where offered. Apply the requested reload. Users can then allow **Generate by translation** in their subtitle preferences. Translation requires a usable source track and a supported language; it does not create a dubbed audio track.

### 10.7. Configure the application and web server

Open **Settings**. Available controls may differ between the web console and native window, and according to options imposed at startup.

| Setting | Purpose |
| --- | --- |
| **Server Port** | Port used to reach the web interface, such as `8080` |
| **Network Mode: Local** | Access only from the machine running Arachnea |
| **Network Mode: Private** | Access from that machine and its local networks |
| **Network Mode: Public** | Also accepts clients from other networks |
| **Entrypoint Root** | Web address prefix, such as `arachnea` for an interface under `/arachnea/` |
| **Current Country** | Automatic detection or correction of the starting country described above |
| Disk and memory cache limits | Maximum cache space; select `K`, `M` or `G` in the form |
| Cache block size | Storage setting that must meet the displayed constraints, including a multiple of `4 K` and a size no larger than the disk and memory limits |
| **Chrome Executable** | Browser used by sources requiring browser-assisted request handling |

In server mode, switching to **Local** through the console requires connecting from the server machine itself and running Arachnea with elevated privileges. The choice may be unavailable in your session. **Public** mode does not configure the router, firewall or HTTPS on its own; for remote publishing, follow the [hosting guide](../arachnea-docker/README.md).

Click **Save Settings** to submit general settings. The message indicates whether they were applied immediately or need a restart. If the port or root changes, the console may redirect to the new address; also update the addresses used on other devices.

A value imposed by the **Command line** may be uneditable in the console. Change the instance's startup options instead. Chrome path changes apply to future browser sessions; an existing session may require a configuration reload or restart.

### 10.8. Offer the Arachnea proxy to another application

The **Settings → Arachnéa Proxy** card, available in the full web console, controls use of the proxy by other applications. It is separate from the **Proxies** group, which supplies relay lists for Arachnea sources.

1. Turn on **Enable local proxy mode**.
2. Choose the port and network mode, then save general settings.
3. Check the effective port and network mode displayed after application.
4. Under **API keys**, enter a **Key label**, then click **Create API key**.
5. Copy the key immediately: its value is shown only once.
6. Configure the other application with the proxy address and port. The password is the API key; the username can be empty or `default`. Options can also be supplied in that name, such as `countries=BE,FR`.

To remove access, use **Revoke** on the key and confirm. New authentications are refused; established tunnels may continue for up to thirty seconds.

When user proxy access is disabled, saved keys are kept but rejected; Arachnea's internal access stays local with an automatic port. Proxy authentication uses an unencrypted HTTP connection: use a secure transport for remote access.

### 10.9. Reload, verify and back up

**Reload Configuration** applies service changes without always restarting the whole application. Read each group's result: an error for one group does not establish that all others failed or succeeded. Reloading may interrupt operations using the internal browser; retry the affected load afterwards.

After a change, check the result in the public interface: source visibility, a search or programme details, then playback if needed. If something fails, note the group, source and message under **Technical details**, without sending passwords or API keys.

To back up or move an instance, stop it and retain all its data and configuration according to the [backup and restore procedure](../server/crates/arachnea-stream/README.md#profile-backup-and-restore). Locations depend on the installation type. Two independent installations do not automatically share accounts, profiles or homes.

## 11. Solve common problems

| Problem | What to try |
| --- | --- |
| No account available | Ask the administrator for an account or follow first-time setup. |
| Sign-in rejected | Use Arachnea credentials; check whether a password change is required. |
| No visible service | Ask the administrator to check enabled sources, then reload. |
| Empty search | Try another title and remove filters; some sources do not support search. |
| Unavailable catalogue or section | Use **Retry**. If it persists, report the affected service and page. |
| Video unavailable | Try another offered server and check access on the source site: location, subscription, provider sign-in or removal of the programme may affect availability. |
| Missing player control | Open **More controls**; if it is still missing, it may not be available for that stream or browser. |
| Missing subtitles | Check available tracks. Translation requires a usable track and a compatible configured service. |
| Incomplete TV listings | Some sources provide few or no programmes. Try **Refresh**; the channel still gives access to live playback. |
| Missing bookmarks or homes | Check the account, profile and instance address. Old local browser data is not automatically imported. |
| Unsaved changes | Restore the connection, check pending saves and reload the affected data before reapplying a conflicting draft. |
| Partly empty personal home | Check source availability, then replace or remove missing references in the editor. |

When reporting a problem, include the Arachnea version, operating system or browser, source, programme and steps taken. Include the useful error message and a screenshot without personal information. Do not send passwords.
