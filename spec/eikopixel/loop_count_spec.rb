# frozen_string_literal: true

require "spec_helper"

RSpec.describe Eikopixel::LoopCount do
  it "plays a given number of times with .times" do
    loop_count = described_class.times(3)

    expect(loop_count.count).to eq(3)
    expect(loop_count.forever?).to be(false)
    expect(loop_count.is_forever?).to be(false)
    expect(loop_count.inspect).to eq("#<Eikopixel::LoopCount times(3)>")
  end

  it "accepts zero plays" do
    expect(described_class.times(0).count).to eq(0)
  end

  it "defaults .new to one play and accepts an Integer" do
    expect(described_class.new.count).to eq(1)
    expect(described_class.new(4).count).to eq(4)
  end

  it "repeats indefinitely with .forever and FOREVER" do
    expect(described_class.forever.count).to be_nil
    expect(described_class.forever.forever?).to be(true)
    expect(described_class::FOREVER).to be_frozen
    expect(described_class::FOREVER.count).to be_nil
    expect(described_class::FOREVER.inspect)
      .to eq("#<Eikopixel::LoopCount forever>")
  end

  it "compares and hashes by repeat policy" do
    expect(described_class.times(3)).to eq(described_class.new(3))
    expect(described_class.times(3).eql?(described_class.new(3))).to be(true)
    expect(described_class.times(3).hash)
      .to eq(described_class.new(3).hash)
    expect(described_class.times(3)).not_to eq(described_class.forever)
    expect(described_class.times(3)).not_to eq(3)
  end

  it "validates the repeat count" do
    expect { described_class.times(-1) }
      .to raise_error(ArgumentError, /count must be an Integer/)
    expect { described_class.times(2**32) }
      .to raise_error(ArgumentError, /count must be an Integer/)
    expect { described_class.times("3") }
      .to raise_error(TypeError, /count must be an Integer/)
    expect { described_class.new(:forever) }
      .to raise_error(TypeError, /count must be an Integer/)
  end
end
