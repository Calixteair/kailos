## Messages of the kailos command line.

cli-usage =
    Usage: kailos --version
           kailos msg <id> [-a name=value]... [--lang en|fr]
cli-error-argument-syntax = Invalid argument: -a expects name=value.
cli-error-argument-value = Invalid value for { $name }: control and format characters are not allowed.
cli-error-id-not-found = The message { $id } is defined in no language.
cli-error-locale = The message files in { $path } cannot be read or are invalid.
cli-warn-argument-missing = The message { $id } needs the argument { $name }.
cli-error-locale-unreadable = Cannot read { $path }: { $reason }.
cli-error-locale-syntax = { $path }, line { $line }: syntax error.
cli-error-locale-duplicate = { $path }: the message { $id } is defined twice.
cli-error-locale-too-large = { $path }: the file is larger than 1 MiB.
cli-error-locale-not-plain = { $path }: the live message { $id } may only use variable placeholders.
cli-error-locale-tab = { $path }: the live message { $id } contains a tab.
cli-error-message-invisible = The message { $id } produces control or format characters.
cli-warn-message-error = The message { $id } did not resolve cleanly: { $reason }.
