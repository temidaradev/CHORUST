find_package(Qt6 6.5 REQUIRED COMPONENTS Core Gui Qml Quick QuickControls2 Multimedia)

qt_standard_project_setup(REQUIRES 6.5)

qt_add_executable(chorust-gui
    src/main.cpp
    src/ChoralBackend.h
    src/ChoralBackend.cpp
)

qt_add_qml_module(chorust-gui
    URI Chorust
    VERSION 1.0
    QML_FILES
        qml/Theme.qml
        qml/Main.qml
        qml/ScoreCanvas.qml
        qml/InspectorPanel.qml
        qml/SolfegeDialog.qml
        qml/ClassicButton.qml
        qml/ClassicCheckBox.qml
        qml/GroupFrame.qml
)

target_link_libraries(chorust-gui PRIVATE
    Qt6::Core
    Qt6::Gui
    Qt6::Qml
    Qt6::Quick
    Qt6::QuickControls2
    Qt6::Multimedia
    chorust_ffi
    pthread
    dl
    m
)
