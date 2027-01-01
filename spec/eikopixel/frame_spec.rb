# frozen_string_literal: true

require "spec_helper"

RSpec.describe Eikopixel::Frame do
  let(:surface) { Eikopixel::Surface.from_rgba8(1, 1, [1, 2, 3, 4]) }
  let(:frame) { described_class.new(surface) }

  it "builds a full-canvas frame at the origin with default framing" do
    expect([frame.x, frame.y]).to eq([0, 0])
    expect(frame.delay).to eq(Eikopixel::FrameDelay::ZERO)
    expect(frame.dispose).to eq(:keep)
    expect(frame.blend).to eq(:source)
    expect(frame.surface).to eq(surface)
  end

  it "keeps its surface as a fresh copy" do
    expect(frame.surface).to be_a(Eikopixel::Surface)
    expect(frame.surface).not_to be(surface)
    expect(frame.surface.pixels).to eq(surface.pixels)
  end

  it "builders return new frames and leave the original unchanged" do
    moved = frame.with_offset(2, 3)
    delayed = frame.with_delay(Eikopixel::FrameDelay.new(3, 100))
    disposed = frame.with_dispose(:background)
    blended = frame.with_blend(:over)

    expect(moved).not_to be(frame)
    expect([moved.x, moved.y]).to eq([2, 3])
    expect(delayed.delay.as_seconds).to be_within(1e-12).of(0.03)
    expect(disposed.dispose).to eq(:background)
    expect(blended.blend).to eq(:over)
  end

  it "leaves the original frame unchanged after builders" do
    frame.with_offset(2, 3).with_dispose(:background).with_blend(:over)

    expect([frame.x, frame.y, frame.dispose, frame.blend])
      .to eq([0, 0, :keep, :source])
  end

  it "chains builders into one frame" do
    built = frame
      .with_offset(2, 3)
      .with_delay(Eikopixel::FrameDelay.new(3, 100))
      .with_dispose(Eikopixel::DisposeOp::BACKGROUND)
      .with_blend(Eikopixel::BlendOp::OVER)

    expect([built.x, built.y]).to eq([2, 3])
    expect(built.delay).to eq(Eikopixel::FrameDelay.new(3, 100))
    expect(built.dispose).to eq(:background)
    expect(built.blend).to eq(:over)
    expect(built.surface).to eq(surface)
  end

  it "accepts Symbols, Strings and Rust variant names for framing" do
    expect(frame.with_dispose("Previous").dispose).to eq(:previous)
    expect(frame.with_dispose("Background").dispose).to eq(:background)
    expect(frame.with_blend("Over").blend).to eq(:over)
    expect(frame.with_blend(:source).blend).to eq(:source)
  end

  it "compares and hashes frames by value" do
    first = frame.with_offset(2, 3)
      .with_delay(Eikopixel::FrameDelay.new(3, 100))
    second = described_class.new(
      Eikopixel::Surface.from_rgba8(1, 1, [1, 2, 3, 4]),
    ).with_offset(2, 3).with_delay(Eikopixel::FrameDelay.new(3, 100))

    expect(first).to eq(second)
    expect(first.eql?(second)).to be(true)
    expect(first.hash).to eq(second.hash)
    expect(first).not_to eq(frame.with_blend(:over))
    expect(first).not_to eq(surface)
  end

  it "distinguishes dispose and offset in equality" do
    expect(frame).not_to eq(frame.with_dispose(:background))
    expect(frame).not_to eq(frame.with_offset(1, 1))
  end

  it "inspects its fields" do
    built = frame.with_offset(2, 3)
      .with_delay(Eikopixel::FrameDelay.new(3, 100))
      .with_dispose(:background).with_blend(:over)

    expect(built.inspect).to eq(
      "#<Eikopixel::Frame x=2 y=3 width=1 height=1 delay=3/100 " \
      "dispose=background blend=over>",
    )
  end

  it "requires a Surface" do
    expect { described_class.new("surface") }
      .to raise_error(TypeError, /surface must be a Eikopixel::Surface/)
  end

  it "rejects invalid framing arguments" do
    expect { frame.with_offset(-1, 0) }
      .to raise_error(ArgumentError, /x must be an Integer/)
    expect { frame.with_offset("2", 3) }
      .to raise_error(TypeError, /x must be an Integer/)
    expect { frame.with_delay(3) }
      .to raise_error(TypeError, /delay must be a Eikopixel::FrameDelay/)
    expect { frame.with_dispose(:erase) }
      .to raise_error(ArgumentError, /unknown dispose operation "erase"/)
    expect { frame.with_blend(:multiply) }
      .to raise_error(ArgumentError, /unknown blend operation "multiply"/)
  end

  it "rejects non-name framing operations" do
    expect { frame.with_dispose(3) }
      .to raise_error(TypeError, /dispose must be a String or Symbol/)
    expect { frame.with_blend(3) }
      .to raise_error(TypeError, /blend must be a String or Symbol/)
  end

  it "names every DisposeOp and BlendOp variant as a Symbol" do
    expect(Eikopixel::DisposeOp::KEEP).to eq(:keep)
    expect(Eikopixel::DisposeOp::BACKGROUND).to eq(:background)
    expect(Eikopixel::DisposeOp::PREVIOUS).to eq(:previous)
    expect(Eikopixel::BlendOp::SOURCE).to eq(:source)
    expect(Eikopixel::BlendOp::OVER).to eq(:over)
  end
end
