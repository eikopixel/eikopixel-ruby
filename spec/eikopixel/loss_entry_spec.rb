# frozen_string_literal: true

require "spec_helper"

RSpec.describe Eikopixel::LossEntry do
  let(:report) do
    built = Eikopixel::LossReport.single("first")
    built.push("second")
    built
  end

  it "builds an entry from a detail and optional code" do
    entry = described_class.new("buffer too short")
    coded = described_class.new(:lost_alpha, :alpha_dropped)

    expect(entry.detail).to eq("buffer too short")
    expect(entry.code).to be_nil
    expect(coded.detail).to eq("lost_alpha")
    expect(coded.code).to eq("alpha_dropped")
    expect(coded.inspect).to eq(
      "#<Eikopixel::LossEntry code=\"alpha_dropped\" detail=\"lost_alpha\">",
    )
  end

  it "validates the detail and code arguments" do
    expect { described_class.new(3) }
      .to raise_error(TypeError, /detail must be a String or Symbol/)
    expect { described_class.new("lost", 3) }
      .to raise_error(TypeError, /code must be a String or Symbol/)
  end

  it "distinguishes entries by code" do
    expect(described_class.new("lost", "a"))
      .not_to eq(described_class.new("lost", "b"))
  end

  it "is one entry per recorded loss, in order" do
    entries = report.entries

    expect(entries).to all(be_a(described_class))
    expect(entries.map(&:detail)).to eq(%w[first second])
    expect(entries.map(&:code)).to eq([nil, nil])
  end

  it "is human-readable through to_s and inspect" do
    entry = report.entries.first

    expect(entry.to_s).to eq("first")
    expect(entry.inspect)
      .to eq("#<Eikopixel::LossEntry detail=\"first\">")
  end

  it "compares and hashes entries by code and detail" do
    first = report.entries.first
    second = Eikopixel::LossReport.single("first").entries.first

    expect(first).to eq(second)
    expect(first.eql?(second)).to be(true)
    expect(first.hash).to eq(second.hash)
    expect(first).not_to eq(report.entries.last)
    expect(first).not_to eq("first")
  end

  it "is empty for a faithful report" do
    expect(Eikopixel::LossReport.new.entries).to eq([])
  end

  it "returns a fresh Array from entries" do
    entries = report.entries
    entries.clear

    expect(report.entries.map(&:detail)).to eq(%w[first second])
  end

  it "is carried by LossError#report from a failed projection" do
    error = nil
    begin
      Eikopixel::Surface.from_rgba8(2, 2, [0] * 4)
    rescue Eikopixel::LossError => e
      error = e
    end

    expect(error.report.entries.map(&:detail)).to eq([error.message])
    expect(error.report.entries.first.code).to be_nil
  end

  it "hashes entries with code and detail" do
    first = described_class.new("lost", "a")
    second = described_class.new("lost", "a")

    expect(first).to eq(second)
    expect(first.eql?(second)).to be(true)
    expect(first.hash).to eq(second.hash)
    expect(first).not_to eq(described_class.new("lost"))
  end
end
