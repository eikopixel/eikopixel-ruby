# frozen_string_literal: true

require "spec_helper"

RSpec.describe Eikopixel::Animation do
  let(:surface) { Eikopixel::Surface.from_rgba8(1, 1, [1, 2, 3, 4]) }
  let(:frame) { Eikopixel::Frame.new(surface).with_offset(2, 3) }
  let(:profile) do
    Eikopixel::IccProfile.named("sRGB IEC61966-2.1", [0xde, 0xad])
  end

  it "starts empty and plays once in sRGB" do
    animation = described_class.new(4, 5)

    expect([animation.width, animation.height]).to eq([4, 5])
    expect(animation.frames).to eq([])
    expect(animation.frame_count).to eq(0)
    expect(animation.loop_count).to eq(Eikopixel::LoopCount.times(1))
    expect([animation.color_space, animation.icc_profile, animation.poster])
      .to eq([:srgb, nil, nil])
  end

  it "inspects its canvas, frame count and loop policy" do
    expect(described_class.new(4, 5).inspect).to eq(
      "#<Eikopixel::Animation width=4 height=5 frames=0 loop_count=times(1)>",
    )
    forever = described_class.new(1, 1)
      .with_loop_count(Eikopixel::LoopCount.forever)

    expect(forever.inspect).to eq(
      "#<Eikopixel::Animation width=1 height=1 frames=0 loop_count=forever>",
    )
  end

  it "validates its canvas dimensions" do
    expect { described_class.new(-1, 2) }
      .to raise_error(ArgumentError, /width must be an Integer/)
    expect { described_class.new(1, 2**32) }
      .to raise_error(ArgumentError, /height must be an Integer/)
    expect { described_class.new("4", 5) }
      .to raise_error(TypeError, /width must be an Integer/)
  end

  it "appends frames in place with push_frame" do
    animation = described_class.new(4, 5)

    expect(animation.push_frame(frame)).to be_nil
    expect(animation.frame_count).to eq(1)
    expect(animation.frames).to eq([frame])
  end

  it "returns fresh frame objects and a fresh Array from frames" do
    animation = described_class.new(4, 5).with_frame(frame)
    frames = animation.frames
    frames.clear

    expect(animation.frame_count).to eq(1)
    expect(animation.frames.first).to eq(frame)
    expect(animation.frames.first).not_to be(frame)
  end

  it "returns the same animation from with_frame and with_loop_count" do
    animation = described_class.new(4, 5)

    expect(animation.with_frame(frame)).to be(animation)
    expect(animation.with_loop_count(Eikopixel::LoopCount::FOREVER))
      .to be(animation)
    expect(animation.frame_count).to eq(1)
    expect(animation.loop_count).to eq(Eikopixel::LoopCount.forever)
  end

  it "sets the shared colour space and ICC profile" do
    animation = described_class.new(4, 5)

    expect(animation.with_color_space("CMYK")).to be(animation)
    expect(animation.with_icc_profile(profile)).to be(animation)
    expect(animation.color_space).to eq(:cmyk)
    expect(animation.icc_profile).to eq(profile)
    expect(animation.icc_profile).not_to be(profile)
  end

  it "sets the still poster surface" do
    poster = Eikopixel::Surface.from_gray8(1, 1, [9])
    animation = described_class.new(4, 5)

    expect(animation.with_poster(poster)).to be(animation)
    expect(animation.poster).to eq(poster)
    expect(animation.poster).not_to be(poster)
  end

  it "chains the builders into one animation" do
    poster = Eikopixel::Surface.from_gray8(1, 1, [9])
    animation = described_class.new(4, 5)
      .with_frame(frame)
      .with_loop_count(Eikopixel::LoopCount.forever)
      .with_color_space(:gray)
      .with_icc_profile(profile)
      .with_poster(poster)

    expect(animation.frame_count).to eq(1)
    expect(animation.loop_count.forever?).to be(true)
    expect(animation.color_space).to eq(:gray)
    expect(animation.icc_profile).to eq(profile)
    expect(animation.poster).to eq(poster)
  end

  it "keeps its defaults after failed builders" do
    animation = described_class.new(2, 2)

    expect { animation.with_color_space(:adobe) }.to raise_error(ArgumentError)
    expect { animation.with_loop_count(3) }.to raise_error(TypeError)
    expect { animation.with_frame("frame") }.to raise_error(TypeError)
    expect(animation.frame_count).to eq(0)
    expect([animation.color_space, animation.loop_count, animation.icc_profile,
            animation.poster])
      .to eq([:srgb, Eikopixel::LoopCount.times(1), nil, nil])
  end

  it "reports invalid builder arguments" do
    animation = described_class.new(2, 2)

    expect { animation.with_color_space(:adobe) }
      .to raise_error(ArgumentError, /unknown color_space "adobe"/)
    expect { animation.with_loop_count(3) }
      .to raise_error(TypeError, /loop_count must be a Eikopixel::LoopCount/)
    expect { animation.with_frame("frame") }
      .to raise_error(TypeError, /frame must be a Eikopixel::Frame/)
    expect { animation.with_icc_profile("profile") }
      .to raise_error(TypeError, /profile must be a Eikopixel::IccProfile/)
    expect { animation.with_poster("poster") }
      .to raise_error(TypeError, /poster must be a Eikopixel::Surface/)
  end

  it "compares and hashes animations by value" do
    base = described_class.new(4, 5).with_frame(frame)
    moved = Eikopixel::Frame.new(surface).with_offset(2, 3)
    same = described_class.new(4, 5).with_frame(moved)
    other = described_class.new(4, 5).with_frame(frame).with_color_space(:gray)

    expect(base).to eq(same)
    expect(base.eql?(same)).to be(true)
    expect(base.hash).to eq(same.hash)
    expect(base).not_to eq(other)
    expect(base).not_to eq(frame)
  end

  it "distinguishes loop policy, profile and poster in equality" do
    base = described_class.new(4, 5)
    forever = described_class.new(4, 5)
      .with_loop_count(Eikopixel::LoopCount.forever)
    profiled = described_class.new(4, 5).with_icc_profile(profile)
    postered = described_class.new(4, 5).with_poster(surface)

    expect(base).not_to eq(forever)
    expect(base).not_to eq(profiled)
    expect(base).not_to eq(postered)
  end

  it "rejects a non-Frame in push_frame" do
    animation = described_class.new(1, 1)

    expect { animation.push_frame("frame") }
      .to raise_error(TypeError, /frame must be a Eikopixel::Frame/)
  end
end
