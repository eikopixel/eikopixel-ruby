# frozen_string_literal: true

module Eikopixel
  # The eikopixel release SSOT, read by the shared native-gem-release
  # train's plan job (leptris/.github .github/scripts/native_plan.rb; see
  # docs/ruby-native-release.md in leptris/.github): the canonical
  # RubyGems platform list, the per-platform ruby minor map and the
  # gnu glibc floors live HERE — never inline any of them in a workflow.
  # Every build matrix, the per-minor completeness gate and the
  # platform-completeness gate consume the plan output derived from
  # this file.
  #
  # Standalone on purpose (no gem dependencies): loaded with a bare ruby.
  module Supported
    # The published platform set (the fleet's ten native platforms;
    # x64-mingw32 excluded — the glibc linux gems carry the explicit
    # "-gnu" suffix so a musl host never resolves them).
    def self.platforms
      %w[
        x86_64-linux-gnu x86_64-linux-musl
        aarch64-linux-gnu aarch64-linux-musl
        arm-linux-gnu arm-linux-musl
        x86_64-darwin arm64-darwin
        x64-mingw-ucrt aarch64-mingw-ucrt
      ]
    end

    # The default minor ladder: one native bundle per Ruby minor
    # (lib/eikopixel/<major>.<minor>/eikopixel_ruby.so).
    DEFAULT_MINORS = %w[3.2 3.3 3.4 4.0 4.1].freeze

    # Per-platform shipped policy. 4.1 is left out on the mingw
    # platforms: magnus 0.9.4's debug.rs passes `index as c_long` (i32
    # there) while Ruby 4.1 declares rb_len_t as int64_t on 64-bit
    # mingw (SIZEOF_RB_LEN_T=8), so it does not compile (E0308); keep
    # them on 3.2-4.0 until a magnus release handles rb_len_t.
    # aarch64-mingw-ucrt ships only 3.4 + 4.0 (what the dock builds;
    # the windows-11-arm runner verifies only those minors).
    MINORS_BY_PLATFORM = {
      "x64-mingw-ucrt" => %w[3.2 3.3 3.4 4.0],
      "aarch64-mingw-ucrt" => %w[3.4 4.0],
    }.freeze

    def self.minors_for(platform)
      MINORS_BY_PLATFORM.fetch(platform, DEFAULT_MINORS)
    end

    # Workflow map shape: "plat:min_a_min_b ..." (underscores between
    # the minors). Built from platforms/minors_for — never a copy.
    def self.minors_map
      platforms.map { |p| "#{p}:#{minors_for(p).join('_')}" }.join(" ")
    end

    # The max GLIBC_2.X symbol version the gnu platform gems bind (the
    # rb-sys-dock image is Ubuntu 22.04, glibc 2.35): the assemble floor
    # gate and the verify-gems container family both consume this.
    # musl/darwin/mingw carry no glibc version strings: nil.
    GLIBC_FLOORS = {
      "x86_64-linux-gnu" => 34,
      "aarch64-linux-gnu" => 34,
      "arm-linux-gnu" => 34,
    }.freeze

    def self.glibc_floor_for(platform)
      GLIBC_FLOORS[platform]
    end
  end
end
