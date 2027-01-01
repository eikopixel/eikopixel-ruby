# frozen_string_literal: true

require "spec_helper"

RSpec.describe Eikopixel::FrameDelay do
  it "defaults to no delay" do
    delay = described_class.new

    expect(delay.numerator).to eq(0)
    expect(delay.denominator).to eq(1)
    expect(delay.as_seconds).to eq(0.0)
    expect(delay).to be_zero
    expect(delay).to eq(described_class::ZERO)
  end

  it "reports an exact rational delay in seconds" do
    delay = described_class.new(3, 100)

    expect(delay.numerator).to eq(3)
    expect(delay.denominator).to eq(100)
    expect(delay.as_seconds).to be_within(1e-12).of(0.03)
    expect(delay.zero?).to be(false)
    expect(delay.is_zero?).to be(false)
  end

  it "normalizes a zero denominator to one" do
    delay = described_class.new(1, 0)

    expect(delay.numerator).to eq(1)
    expect(delay.denominator).to eq(1)
    expect(delay.as_seconds).to eq(1.0)
    expect(described_class.new(0, 0)).to be_zero
  end

  it "exposes ZERO and .zero as the no-delay value" do
    expect(described_class::ZERO).to be_frozen
    expect(described_class.zero).to eq(described_class::ZERO)
    expect(described_class.zero.numerator).to eq(0)
    expect(described_class.zero.denominator).to eq(1)
  end

  it "compares and hashes by numerator and denominator" do
    first = described_class.new(3, 100)
    second = described_class.new(3, 100)

    expect(first).to eq(second)
    expect(first.eql?(second)).to be(true)
    expect(first.hash).to eq(second.hash)
    expect(first).not_to eq(described_class.new(1, 0))
    expect(first).not_to eq("3/100")
  end

  it "inspects its fraction" do
    expect(described_class.new(3, 100).inspect)
      .to eq("#<Eikopixel::FrameDelay numerator=3 denominator=100>")
  end

  it "rejects out-of-range and non-Integer components" do
    expect { described_class.new(-1, 1) }
      .to raise_error(ArgumentError, /numerator must be an Integer/)
    expect { described_class.new(1, 2**32) }
      .to raise_error(ArgumentError, /denominator must be an Integer/)
    expect { described_class.new("3", 100) }
      .to raise_error(TypeError, /numerator must be an Integer/)
    expect { described_class.new(1.5, 100) }
      .to raise_error(TypeError, /numerator must be an Integer/)
  end
end
