#!/usr/bin/env ruby
# frozen_string_literal: true

# The shared release train's smoke entry point (scripts/gem_smoke.rb:
# the default `smoke_script` of leptris/.github native-gem-release.yml).
# The installed-gem round trip has one home:
# .github/scripts/test_installed_gem.rb. Load it so the check is never
# duplicated.
load File.expand_path("../.github/scripts/test_installed_gem.rb", __dir__)
