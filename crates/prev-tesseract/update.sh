#!/usr/bin/env bash
# Fetches the sources of Tesseract and Leptonica that prev builds, leaving
# out what prev does not: Tesseract's program and training tools, the
# recognizer of its version 3 with what only that uses, and everything of
# Leptonica but its code. The files kept are as published, but for
# version.h, in which Tesseract's own build fills in the version.
#
# To update, change the versions and checksums. New files that belong to
# the older recognizer hold nothing without it, and can stay or join the
# list below.
set -euo pipefail

tesseract=5.5.6
tesseract_sum=0344a7f4dee60cb59aa3898537db71e704657e7ed5d1ab3d4abf21f15c8a6cdd
leptonica=1.87.0
leptonica_sum=fa2b40c5caea96d1bb93a97486262aed8731b69ce25a84a6bf5d25323e33f631

here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# Unpacks the archive at $1, with the checksum $2, into the folder $3.
fetch() {
    curl -fsSL -o "$work/archive.tgz" "$1"
    echo "$2  $work/archive.tgz" | sha256sum --check --quiet
    mkdir "$work/$3"
    tar -xzf "$work/archive.tgz" -C "$work/$3" --strip-components 1
}
fetch "https://github.com/tesseract-ocr/tesseract/archive/refs/tags/$tesseract.tar.gz" \
    "$tesseract_sum" tesseract
fetch "https://github.com/DanBloomberg/leptonica/archive/refs/tags/$leptonica.tar.gz" \
    "$leptonica_sum" leptonica

rm -rf "$here/tesseract" "$here/leptonica"
mkdir -p "$here/tesseract" "$here/leptonica/src"
cp "$work"/leptonica/src/*.[ch] "$here/leptonica/src/"
rm -f "$here/leptonica/src/endianness.h"
cp "$work/leptonica/leptonica-license.txt" "$here/leptonica/"
cp -r "$work"/tesseract/{AUTHORS,LICENSE,include,src} "$here/tesseract/"

cd "$here/tesseract/include/tesseract"
IFS=. read -r major minor micro <<<"$tesseract"
sed -e "s/@GENERIC_MAJOR_VERSION@/$major/" -e "s/@GENERIC_MINOR_VERSION@/$minor/" \
    -e "s/@GENERIC_MICRO_VERSION@/$micro/" -e "s/@PACKAGE_VERSION@/$tesseract/" \
    version.h.in >version.h
rm version.h.in

cd "$here/tesseract/src"
rm svpaint.cpp
rm tesseract.cpp
rm tesseract.rc
rm -r training
rm ccmain/{adaptions,docqual,equationdetect,fixspace,fixxht,osdetect,par_control,recogtraining,superscript,tessbox,tfacepp}.cpp
rm ccstruct/{fontinfo,params_training_featdef}.cpp
rm ccutil/{ambigs,bitvector,indexmapbidi}.cpp
rm classify/{adaptive,adaptmatch,blobclass,cluster,clusttool,cutoffs,featdefs,float2int,fpoint,intfeaturespace,intfx,intmatcher,intproto,kdtree,mfoutline,mfx,normfeat,normmatch,ocrfeatures,outfeat,picofeat,protos,shapeclassifier,shapetable,tessclassifier,trainingsample}.cpp
rm dict/{hyphen,permdawg}.cpp
rm lstm/generate_lut.py
rm wordrec/{associate,chop,chopper,drawfx,findseam,gradechop,language_model,lm_consistency,lm_pain_points,lm_state,outlines,params_model,pieces,plotedges,render,segsearch,wordclass}.cpp
