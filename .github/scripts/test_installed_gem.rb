#!/usr/bin/env ruby
# frozen_string_literal: true

# Installed-gem smoke test: runs AFTER `gem install pkg/eikopixel-*.gem`
# (never from the source tree). Verifies the native extension loads and the
# Eikogram Pixel Model surface constructs, reads pixels, and reports losses.

require "eikopixel"

pixels = "\x07\x00\x00\xff\x07\x00\x00\xff".b
surface = Eikopixel::Surface.from_rgba8(2, 1, pixels)
abort "FAIL: expected width 2, got #{surface.width}" unless surface.width == 2
abort "FAIL: expected height 1, got #{surface.height}" unless surface.height == 1
abort "FAIL: expected stride 8, got #{surface.stride}" unless surface.stride == 8
abort "FAIL: expected color type :rgba8" unless surface.color_type == :rgba8
abort "FAIL: expected color space :srgb" unless surface.color_space == :srgb
abort "FAIL: expected rgba8 pixels" unless surface.rgba8_pixels == pixels

begin
  Eikopixel::Surface.from_rgba8(2, 2, [0] * 4)
  abort "FAIL: expected Eikopixel::LossError"
rescue Eikopixel::LossError => e
  abort "FAIL: expected loss report" unless e.report.faithful? == false
  abort "FAIL: expected message" unless e.message.include?("expects 16 bytes")
  abort "FAIL: expected loss entry" unless
    e.report.entries.first.detail == e.message
end

profile = Eikopixel::IccProfile.named("sRGB IEC61966-2.1", [0xde, 0xad])
wide = Eikopixel::Surface.from_rgba16(2, 1, (0..15).to_a)
wide = wide.with_icc_profile(profile)
pixel = wide.rgba16_at(0, 0)
name = wide.icc_profile.name
bits = Eikopixel::ColorType.channel_bits(:rgba16)
abort "FAIL: expected RGBA-16 pixel" unless pixel == [1, 515, 1029, 1543]
abort "FAIL: expected ICC name" unless name == "sRGB IEC61966-2.1"
abort "FAIL: expected layout geometry" unless bits == 16
abort "FAIL: expected big-endian bytes" unless
  wide.rgba16_pixels == (0..15).to_a.pack("C*")

frame = Eikopixel::Frame.new(wide)
  .with_delay(Eikopixel::FrameDelay.new(3, 100))
  .with_dispose(Eikopixel::DisposeOp::BACKGROUND)
  .with_blend(Eikopixel::BlendOp::OVER)
animation = Eikopixel::Animation.new(2, 1)
  .with_frame(frame)
  .with_loop_count(Eikopixel::LoopCount::FOREVER)
abort "FAIL: expected animation frame" unless animation.frame_count == 1
entry = Eikopixel::LossReport.single("x").entries.first
abort "FAIL: expected loss entry" unless entry.detail == "x"

puts "PASS: eikopixel #{Eikopixel::VERSION} native extension loaded " \
     "(#{surface.width}x#{surface.height} #{surface.color_type})"
