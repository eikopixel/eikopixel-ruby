# frozen_string_literal: true

require "spec_helper"

RSpec.describe Eikopixel::IccProfile do
  it "holds unnamed raw profile bytes" do
    profile = described_class.new([1, 2, 3])

    expect(profile.data).to eq("\x01\x02\x03".b)
    expect(profile.data.encoding).to eq(Encoding::BINARY)
    expect(profile.name).to be_nil
    expect(profile.inspect)
      .to eq("#<Eikopixel::IccProfile data=3 bytes>")
  end

  it "accepts a String buffer and an optional carried name" do
    profile = described_class.new("\xde\xad".b, "Display P3")

    expect(profile.data).to eq("\xde\xad".b)
    expect(profile.name).to eq("Display P3")
    expect(profile.inspect).to eq(
      "#<Eikopixel::IccProfile name=\"Display P3\" data=2 bytes>",
    )
  end

  it "builds a named profile with named(name, data)" do
    profile = described_class.named(:sRGB, [0xde, 0xad])

    expect(profile.name).to eq("sRGB")
    expect(profile.data).to eq("\xde\xad".b)
    expect(profile).to eq(described_class.new([0xde, 0xad], "sRGB"))
  end

  it "treats a nil name as unnamed" do
    expect(described_class.new([1], nil).name).to be_nil
  end

  it "returns copies of its data and name" do
    profile = described_class.named("sRGB", [1, 2])
    profile.data << "\x03"
    profile.name << "!"

    expect(profile.data).to eq("\x01\x02".b)
    expect(profile.name).to eq("sRGB")
  end

  it "compares and hashes by data and name" do
    first = described_class.new([1, 2], "P3")
    second = described_class.new("\x01\x02".b, :P3)

    expect(first).to eq(second)
    expect(first.eql?(second)).to be(true)
    expect(first.hash).to eq(second.hash)
    expect(first).not_to eq(described_class.new([1, 2]))
    expect(first).not_to eq("P3")
  end

  it "validates the data and name arguments" do
    expect { described_class.new(3) }
      .to raise_error(TypeError, /data must be a String or an Array/)
    expect { described_class.new([1, 256]) }
      .to raise_error(ArgumentError, /data must contain Integers in 0\.\.255/)
    expect { described_class.new([1], 3) }
      .to raise_error(TypeError, /name must be a String or Symbol/)
    expect { described_class.named("sRGB", 3) }
      .to raise_error(TypeError, /data must be a String or an Array/)
  end
end
